package dev.simomistralii.curvelab.service

import android.app.*
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.core.app.NotificationCompat
import dev.simomistralii.curvelab.core.Native
import kotlinx.coroutines.*
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Runs a long attack past the point where the UI would be frozen, with a
 * visible and stoppable notification. The result survives the activity.
 */
class AttackService : Service() {
    companion object {
        const val CHANNEL = "attack"
        const val NOTIF = 42
        val progress = kotlinx.coroutines.flow.MutableStateFlow(AttackProgress())
    }

    data class AttackProgress(
        val running: Boolean = false,
        val ops: Int = 0,
        val found: Long? = null,
        val done: Boolean = false,
    )

    private val scope = CoroutineScope(Dispatchers.Default + SupervisorJob())
    private val cancelled = AtomicBoolean(false)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val kind = intent?.getStringExtra("kind") ?: "bsgs"
        val bits = intent?.getIntExtra("bits", 16) ?: 16
        val budget = intent?.getIntExtra("budget", 64) ?: 64

        val nm = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            nm.createNotificationChannel(
                NotificationChannel(CHANNEL, "Attack runs", NotificationManager.IMPORTANCE_LOW)
            )
        }
        val stop = PendingIntent.getService(
            this, 0, Intent(this, AttackService::class.java).putExtra("stop", true),
            PendingIntent.FLAG_IMMUTABLE
        )
        val notif = NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle("Curve Lab attack running")
            .setContentText("$kind at $bits bits")
            .setSmallIcon(android.R.drawable.stat_sys_download)
            .setOngoing(true)
            .addAction(0, "Stop", stop)
            .build()
        startForeground(NOTIF, notif)

        if (intent?.getBooleanExtra("stop", false) == true) {
            cancelled.set(true)
            stopSelf()
            return START_NOT_STICKY
        }

        progress.value = AttackProgress(running = true)
        scope.launch {
            val k = (1..1000).random()
            val newJob = Native.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
            val job = runCatching { JSONObject(newJob).optInt("job", -1) }.getOrDefault(-1)
            if (job < 0) { stopSelf(); return@launch }
            var done = false
            while (!done && !cancelled.get() && isActive) {
                val r = Native.call(Native.OP_JOB_STEP, "job=$job|budget=$budget")
                runCatching {
                    val o = JSONObject(r)
                    done = o.optBoolean("done")
                    progress.value = AttackProgress(
                        running = !done,
                        ops = o.optInt("ops"),
                        found = if (o.isNull("found")) null else o.optLong("found"),
                        done = done,
                    )
                    nm.notify(NOTIF, NotificationCompat.Builder(this@AttackService, CHANNEL)
                        .setContentTitle(if (done) "Attack finished" else "Attack running")
                        .setContentText("${o.optInt("ops")} group operations")
                        .setSmallIcon(android.R.drawable.stat_sys_download)
                        .setOngoing(!done)
                        .build())
                }
                delay(16)
            }
            if (cancelled.get()) Native.call(Native.OP_JOB_CANCEL, "job=$job")
            progress.value = progress.value.copy(running = false, done = true)
            stopSelf()
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        cancelled.set(true)
        scope.cancel()
        super.onDestroy()
    }
}
