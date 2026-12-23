package dev.simomistralii.curvelab.work

import android.content.Context
import androidx.work.*
import dev.simomistralii.curvelab.BuildConfig
import dev.simomistralii.curvelab.data.Store
import dev.simomistralii.curvelab.data.WatchEntry
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit
import org.json.JSONObject

/**
 * Balance checks through WorkManager: the system decides when these run, which
 * is roughly every 15 minutes at best and later when idle or low on battery.
 * Off unless the owner turns the lookup on.
 */
class BalanceWorker(appContext: Context, params: WorkerParameters) : Worker(appContext, params) {
    override fun doWork(): Result {
        val store = Store(applicationContext)
        if (!store.esploraEnabled) return Result.success()
        val base = store.esploraServer.trim().trimEnd('/')
        // http reaches a node on a home network and nothing else, so it is
        // allowed only when that has been turned on deliberately. Refusing here
        // rather than letting the platform drop the connection is what makes the
        // failure visible instead of a row that never updates.
        if (!base.startsWith("https://") && !(store.allowCleartext && base.startsWith("http://"))) {
            return Result.failure()
        }
        val entries = store.load()
        val previous = entries.associate { it.address to (it.balanceSats to it.txCount) }
        var rateLimited = false
        for (i in entries.indices) {
            if (isStopped) break
            val e = entries[i]
            val fetched: WatchEntry? = runCatching {
                val url = URL("$base/address/${e.address}")
                val conn = (url.openConnection() as HttpURLConnection).apply {
                    connectTimeout = 8000
                    readTimeout = 8000
                    instanceFollowRedirects = false
                    setRequestProperty("User-Agent", "CurveLab/${BuildConfig.VERSION_NAME}")
                }
                val code = conn.responseCode
                if (code == 429 || code == 503) { rateLimited = true; null }
                else if (code != 200) null
                else {
                    val body = conn.inputStream.bufferedReader().use { it.readText() }
                    val stats = JSONObject(body).getJSONObject("chain_stats")
                    val funded = stats.getLong("funded_txo_sum")
                    val spent = stats.getLong("spent_txo_sum")
                    e.copy(
                        balanceSats = funded - spent,
                        txCount = stats.getInt("tx_count"),
                        checkedAt = System.currentTimeMillis()
                    )
                }
            }.getOrNull()
            if (fetched != null) entries[i] = fetched
        }
        store.save(entries)

        // Alert only on a real change, and only while the lookup is on.
        val changed = entries.filter { e ->
            val before = previous[e.address] ?: return@filter false
            before.first != e.balanceSats || before.second != e.txCount
        }
        if (changed.isNotEmpty()) notify(applicationContext, changed, store.lang)

        // A rate-limited run is retried with WorkManager's own backoff rather
        // than reported as a success that checked nothing.
        return if (rateLimited) Result.retry() else Result.success()
    }

    companion object {
        private const val CHANNEL = "watchlist"
        const val UNIQUE = "balance"

        /** The notification follows the language chosen in the app, not the system's. */
        private fun line(lang: String, en: String, fr: String, ar: String) = when (lang) {
            "fr" -> fr
            "ar" -> ar
            else -> en
        }

        fun notify(context: Context, changed: List<WatchEntry>, lang: String = "en") {
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as android.app.NotificationManager
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
                nm.createNotificationChannel(
                    android.app.NotificationChannel(
                        CHANNEL,
                        line(lang, "Watchlist activity", "Activité de la liste de suivi", "نشاط قائمة المراقبة"),
                        android.app.NotificationManager.IMPORTANCE_DEFAULT
                    )
                )
            }
            val who = changed.first().name.ifBlank { changed.first().address.take(12) }
            val text = if (changed.size == 1)
                line(lang, "$who changed", "$who a changé", "$who تغيّر")
            else line(lang,
                "${changed.size} watched addresses changed",
                "${changed.size} adresses suivies ont changé",
                "${changed.size} عناوين متابَعة تغيّرت")
            val lag = line(lang,
                "Checked by the system scheduler, so this can lag by 15 minutes or more, and later when the phone is idle.",
                "Vérifié par le planificateur du système : un retard de 15 minutes ou plus est normal, et davantage si le téléphone est inactif.",
                "يتحقّق مجدول النظام، لذا قد يتأخّر هذا 15 دقيقة أو أكثر، وأبعد حين يكون الهاتف خاملًا.")
            val n = androidx.core.app.NotificationCompat.Builder(context, CHANNEL)
                .setContentTitle(line(lang, "Watchlist activity", "Activité de la liste de suivi", "نشاط قائمة المراقبة"))
                .setContentText("$text. $lag")
                .setStyle(androidx.core.app.NotificationCompat.BigTextStyle().bigText("$text.\n\n$lag"))
                .setSmallIcon(android.R.drawable.stat_notify_sync)
                .setAutoCancel(true)
                .build()
            nm.notify(7, n)
        }

        fun schedule(context: Context) {
            val req = PeriodicWorkRequestBuilder<BalanceWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder()
                    .setRequiredNetworkType(NetworkType.CONNECTED)
                    .setRequiresBatteryNotLow(true)
                    .build())
                .setBackoffCriteria(BackoffPolicy.EXPONENTIAL, 15, TimeUnit.MINUTES)
                .build()
            WorkManager.getInstance(context)
                .enqueueUniquePeriodicWork(UNIQUE, ExistingPeriodicWorkPolicy.KEEP, req)
        }

        fun cancel(context: Context) {
            WorkManager.getInstance(context).cancelUniqueWork(UNIQUE)
        }
    }
}
