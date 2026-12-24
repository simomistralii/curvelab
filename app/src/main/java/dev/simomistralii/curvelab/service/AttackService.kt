package dev.simomistralii.curvelab.service

import android.app.*
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import dev.simomistralii.curvelab.core.Native
import dev.simomistralii.curvelab.data.Store
import kotlinx.coroutines.*
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Runs a search past the point where the screen would have to stay open, with a
 * visible and stoppable notification.
 *
 * It takes over the job the Attacks screen started, by id, instead of starting a
 * second search of its own: handing the run over this way is what makes "keep
 * going" mean the same search rather than a new one that throws away the work
 * already done. If no id is passed it starts its own, which is what the Race
 * screen and a cold start need.
 */
class AttackService : Service() {
    companion object {
        const val CHANNEL = "attack"
        const val NOTIF = 42
        val progress = kotlinx.coroutines.flow.MutableStateFlow(AttackProgress())

        fun start(
            context: Context, job: Int, kind: String, bits: Int, burst: Int, sliceMs: Int,
            curve: String = "toy",
        ) {
            val i = Intent(context, AttackService::class.java)
                .putExtra("job", job)
                .putExtra("kind", kind)
                .putExtra("bits", bits)
                .putExtra("budget", burst)
                .putExtra("ms", sliceMs)
                .putExtra("curve", curve)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) context.startForegroundService(i)
            else context.startService(i)
        }

        fun stop(context: Context) {
            context.startService(
                Intent(context, AttackService::class.java).putExtra("stop", true)
            )
        }
    }

    data class AttackProgress(
        val running: Boolean = false,
        val job: Int = -1,
        val ops: Long = 0,
        val found: Long? = null,
        // A secp256k1 run answers with a 256-bit key, which no Long holds.
        val foundHex: String? = null,
        val done: Boolean = false,
        val elapsedMs: Long = 0,
    )

    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())
    private val cancelled = AtomicBoolean(false)
    private var worker: Job? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val kind = intent?.getStringExtra("kind") ?: "bsgs"
        val bits = intent?.getIntExtra("bits", 16) ?: 16
        val budget = intent?.getIntExtra("budget", 64) ?: 64
        val sliceMs = intent?.getIntExtra("ms", 16) ?: 16
        val handedOver = intent?.getIntExtra("job", -1) ?: -1
        val curve = intent?.getStringExtra("curve") ?: "toy"

        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            nm.createNotificationChannel(
                NotificationChannel(CHANNEL, "Attack runs", NotificationManager.IMPORTANCE_LOW)
            )
        }
        startForeground(NOTIF, notification(
            kind, bits, curve, say("starting", "démarrage", "جارٍ البدء"), ongoing = true))

        if (intent?.getBooleanExtra("stop", false) == true) {
            cancelled.set(true)
            stopSelf()
            return START_NOT_STICKY
        }
        // A stop leaves this true, and the service object can outlive the
        // stopSelf that followed it: a run started in that window would have
        // left the loop at once and done nothing, without saying so.
        cancelled.set(false)
        // A second start while one run is in flight would otherwise step the same
        // job from two threads at once.
        if (worker?.isActive == true) return START_NOT_STICKY

        progress.value = AttackProgress(running = true, job = handedOver)
        worker = scope.launch {
            val job = if (handedOver >= 0) handedOver else {
                val k = (1..1000).random()
                val fresh = Native.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
                runCatching { JSONObject(fresh).optInt("job", -1) }.getOrDefault(-1)
            }
            if (job < 0) {
                progress.value = AttackProgress(running = false, done = true)
                stopSelf()
                return@launch
            }
            val started = System.currentTimeMillis()
            var done = false
            var lastPost = 0L
            while (!done && !cancelled.get() && isActive) {
                val r = Native.call(Native.OP_JOB_STEP, "job=$job|budget=$budget|ms=$sliceMs")
                runCatching {
                    val o = JSONObject(r)
                    if (!o.optBoolean("ok", true)) { done = true; return@runCatching }
                    done = o.optBoolean("done")
                    progress.value = AttackProgress(
                        running = !done,
                        job = job,
                        ops = o.optLong("ops"),
                        found = if (o.isNull("found")) null else o.optLong("found"),
                        foundHex = if (o.isNull("found")) null else o.optString("found"),
                        done = done,
                        elapsedMs = System.currentTimeMillis() - started,
                    )
                    // Once a second is enough: a notification per step is a
                    // notification the system throttles anyway.
                    val now = System.currentTimeMillis()
                    if (done || now - lastPost > 1000) {
                        lastPost = now
                        val n = o.optLong("ops")
                        nm.notify(NOTIF, notification(
                            kind, bits, curve,
                            say("$n group operations", "$n opérations de groupe", "$n عملية زمرية"),
                            ongoing = !done
                        ))
                    }
                }
                yield()
            }
            if (cancelled.get()) Native.call(Native.OP_JOB_CANCEL, "job=$job")
            progress.value = progress.value.copy(running = false, done = true)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    // The app's language, as the Settings screen set it. A notification is
    /// built outside Compose, so it cannot reach `tr` and reads the same
    /// preference for itself.
    private fun say(en: String, fr: String, ar: String): String =
        when (Store(this).lang) {
            "fr" -> fr
            "ar" -> ar
            else -> en
        }

    private fun notification(
        kind: String, bits: Int, curve: String, line: String, ongoing: Boolean,
    ): Notification {
        val stop = PendingIntent.getService(
            this, 1, Intent(this, AttackService::class.java).putExtra("stop", true),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        )
        return NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle(
                if (!ongoing) say("Curve Lab: run finished", "Curve Lab : course terminée",
                    "Curve Lab: انتهى التشغيل")
                else if (curve == "secp256k1") say(
                    "Curve Lab: $kind on secp256k1, key in $bits bits",
                    "Curve Lab : $kind sur secp256k1, clé sur $bits bits",
                    "Curve Lab: $kind على secp256k1، مفتاح في $bits بت")
                else say(
                    "Curve Lab: $kind on a toy curve of $bits bits",
                    "Curve Lab : $kind sur une courbe jouet de $bits bits",
                    "Curve Lab: $kind على منحنى صغير من $bits بت")
            )
            .setContentText(line)
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(ongoing)
            .setOnlyAlertOnce(true)
            .apply { if (ongoing) addAction(0, say("Stop", "Arrêter", "إيقاف"), stop) }
            .build()
    }

    override fun onDestroy() {
        cancelled.set(true)
        scope.cancel()
        super.onDestroy()
    }
}
