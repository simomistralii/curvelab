package dev.simomistralii.curvelab.ui

import android.app.Activity
import android.content.Context
import android.os.BatteryManager
import android.os.Debug
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.app.FrameMetricsAggregator
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import dev.simomistralii.curvelab.data.Measurement
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

@Composable
fun MeasurementsScreen(model: AppModel) {
    val context = LocalContext.current
    var running by remember { mutableStateOf(false) }
    var progress by remember { mutableStateOf(0f) }
    var last by remember { mutableStateOf<Measurement?>(null) }
    val scroll = rememberScrollState()

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { u -> context.contentResolver.openOutputStream(u)?.use { it.write(model.exportMeasurements().toByteArray()) } }
    }

    LaunchedEffect(running) {
        if (!running) return@LaunchedEffect
        val bm = context.getSystemService(Context.BATTERY_SERVICE) as BatteryManager
        val startCharge = bm.getLongProperty(BatteryManager.BATTERY_PROPERTY_CHARGE_COUNTER)
        val startLevel = bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        val agg = FrameMetricsAggregator(FrameMetricsAggregator.TOTAL_DURATION)
        (context as? Activity)?.let { agg.add(it) }
        val started = System.currentTimeMillis()
        val duration = 30_000L
        var ops = 0L

        withContext(Dispatchers.Default) {
            var job = runCatching {
                JSONObject(Core.call(Native.OP_JOB_NEW, "kind=bsgs|bits=16|k=424242")).optInt("job", -1)
            }.getOrDefault(-1)
            var rounds = 0
            while (System.currentTimeMillis() - started < duration) {
                if (job < 0) break
                val r = Core.call(Native.OP_JOB_STEP, "job=${job}|budget=${model.effort.burst}|ms=${model.effort.sliceMs}")
                runCatching { ops = JSONObject(r).optLong("ops") }
                rounds++
                if (rounds % 4 == 0) {
                    progress = ((System.currentTimeMillis() - started).toFloat() / duration).coerceIn(0f, 1f)
                    delay(1)
                }
                // a fresh instance keeps the engine working for the whole window
                if (rounds % 400 == 0) {
                    job = runCatching {
                        JSONObject(Core.call(Native.OP_JOB_NEW, "kind=bsgs|bits=16|k=${(1..60000).random()}"))
                            .optInt("job", -1)
                    }.getOrDefault(-1)
                }
            }
        }
        val elapsed = System.currentTimeMillis() - started
        (context as? Activity)?.let { agg.remove(it) }
        val metrics = agg.getMetrics()
        val hist = metrics?.getOrNull(FrameMetricsAggregator.TOTAL_INDEX)
        var frames = 0
        var sum = 0L
        val buckets = mutableListOf<Pair<Int, Int>>()
        if (hist != null) {
            for (i in 0 until hist.size()) {
                val ms = hist.keyAt(i)
                val count = hist.valueAt(i)
                frames += count; sum += ms.toLong() * count
                buckets.add(ms to count)
            }
        }
        buckets.sortBy { it.first }
        var acc = 0; var p90 = 0
        for ((ms, count) in buckets) { acc += count; if (acc >= frames * 0.9) { p90 = ms; break } }

        val endCharge = bm.getLongProperty(BatteryManager.BATTERY_PROPERTY_CHARGE_COUNTER)
        val endLevel = bm.getIntProperty(BatteryManager.BATTERY_PROPERTY_CAPACITY)
        val m = Measurement(
            id = "m-${System.currentTimeMillis()}",
            at = System.currentTimeMillis(),
            durationMs = elapsed,
            effort = model.effort.label,
            pssKb = Debug.getPss().toLong(),
            frameAvgMs = if (frames > 0) sum.toDouble() / frames else 0.0,
            frameP90Ms = p90.toDouble(),
            frames = frames,
            chargeDeltaUah = (endCharge - startCharge).coerceAtLeast(0),
            levelStart = startLevel,
            levelEnd = endLevel,
            ops = ops,
            device = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL} (API ${android.os.Build.VERSION.SDK_INT})",
        )
        model.addMeasurement(m)
        last = m
        progress = 1f
        running = false
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Measurements", "Mesures", "القياسات"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("A fixed 30-second protocol at the current effort level. This is how the unmeasured numbers stop being unmeasured.", "Un protocole fixe de 30 secondes au niveau d'effort courant. C'est ainsi que les nombres non mesurés cessent de l'être.", "بروتوكول ثابت لثلاثين ثانية عند مستوى الجهد الحالي. وهكذا تكفّ الأرقام غير المقيسة عن ذلك."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Button(enabled = !running, onClick = { running = true; progress = 0f }) {
            Text(if (running) tr("Measuring…", "Mesure…", "جارٍ القياس…") else tr("Run the protocol (30 s)", "Lancer le protocole (30 s)", "شغّل البروتوكول (30 ثانية)"))
        }
        if (running) LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth())

        (last ?: model.measurements.firstOrNull())?.let { m ->
            Panel(accent = Mint) {
                SectionTitle(tr("Result", "Résultat", "النتيجة"), m.effort)
                KeyValue("duration", "${m.durationMs} ms")
                KeyValue("group ops", m.ops.toString())
                KeyValue("process PSS", "${m.pssKb} KB")
                KeyValue("frame avg", String.format("%.1f ms", m.frameAvgMs))
                KeyValue("frame p90", String.format("%.0f ms", m.frameP90Ms))
                KeyValue("frames", m.frames.toString())
                KeyValue("charge delta", "${m.chargeDeltaUah} uAh")
                KeyValue("drain estimate", String.format("%.1f mAh/h", m.drainMahPerHour))
                KeyValue("battery", "${m.levelStart}% -> ${m.levelEnd}%")
                Spacer(Modifier.height(4.dp))
                Label(m.device)
            }
        }

        if (model.measurements.size > 1) {
            Panel {
                SectionTitle(tr("By effort level", "Par niveau d'effort", "حسب مستوى الجهد"), "${model.measurements.size}")
                model.measurements.groupBy { it.effort }.forEach { (effort, list) ->
                    val avg = list.averageBy { it.drainMahPerHour }
                    val ops = list.averageBy { it.ops.toDouble() }
                    KeyValue(effort, String.format("%.1f mAh/h · %.0f ops", avg, ops))
                }
            }
        }

        HonestyCard(
            tr("What this protocol can and cannot tell you", "Ce que ce protocole peut dire et ne peut pas dire", "ما يستطيع هذا البروتوكول قوله وما لا يستطيعه"),
            "PSS is sampled once at the end, so it is the process footprint, not a per-screen peak. " +
                "Frame durations come from the system's own aggregator for this activity, so they include " +
                "everything the screen did. The charge counter is coarse: on a 30-second run it may not " +
                "move at all, and a zero delta means the counter did not tick, not that the app used no power. " +
                "Nothing here is a laboratory measurement."
        )

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { exportLauncher.launch("curvelab-measurements.json") },
                enabled = model.measurements.isNotEmpty()) { Text(tr("Export", "Exporter", "تصدير")) }
        }
    }
}

private fun List<Measurement>.averageBy(f: (Measurement) -> Double): Double =
    if (isEmpty()) 0.0 else sumOf(f) / size
