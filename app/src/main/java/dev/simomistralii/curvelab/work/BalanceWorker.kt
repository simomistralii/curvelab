package dev.simomistralii.curvelab.work

import android.content.Context
import androidx.work.*
import dev.simomistralii.curvelab.data.Store
import dev.simomistralii.curvelab.data.WatchEntry
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.TimeUnit
import org.json.JSONObject

/**
 * Balance checks through WorkManager: the system decides when these run, which
 * is roughly every 15 minutes at best and later when idle or low on battery.
 * Off unless the user turns the lookup on.
 */
class BalanceWorker(appContext: Context, params: WorkerParameters) : Worker(appContext, params) {
    override fun doWork(): Result {
        val store = Store(applicationContext)
        if (!store.esploraEnabled) return Result.success()
        val entries = store.load()
        val previous = entries.associate { it.address to (it.balanceSats to it.txCount) }
        for (i in entries.indices) {
            val e = entries[i]
            val fetched: WatchEntry? = runCatching {
                val url = URL("${store.esploraServer}/address/${e.address}")
                val conn = (url.openConnection() as HttpURLConnection).apply {
                    connectTimeout = 8000
                    readTimeout = 8000
                    setRequestProperty("User-Agent", "CurveLab/0.1")
                }
                if (conn.responseCode != 200) {
                    null
                } else {
                    val body = conn.inputStream.bufferedReader().readText()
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
        if (changed.isNotEmpty()) notify(applicationContext, changed)

        return Result.success()
    }

    companion object {
        private const val CHANNEL = "watchlist"

        fun notify(context: Context, changed: List<dev.simomistralii.curvelab.data.WatchEntry>) {
            val nm = context.getSystemService(Context.NOTIFICATION_SERVICE) as android.app.NotificationManager
            if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.O) {
                nm.createNotificationChannel(
                    android.app.NotificationChannel(CHANNEL, "Watchlist activity", android.app.NotificationManager.IMPORTANCE_DEFAULT)
                )
            }
            val text = if (changed.size == 1)
                "${changed.first().name.ifBlank { changed.first().address.take(12) }} changed"
            else "${changed.size} watched addresses changed"
            val n = androidx.core.app.NotificationCompat.Builder(context, CHANNEL)
                .setContentTitle("Watchlist activity")
                .setContentText("$text. Checked by the system scheduler, so this can lag by 15 minutes or more.")
                .setStyle(androidx.core.app.NotificationCompat.BigTextStyle()
                    .bigText("$text.\n\nChecked by the system scheduler, so this can lag by 15 minutes or more, and later when the phone is idle."))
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
                .build()
            WorkManager.getInstance(context)
                .enqueueUniquePeriodicWork("balance", ExistingPeriodicWorkPolicy.KEEP, req)
        }
    }
}
