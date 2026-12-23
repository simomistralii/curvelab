package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

@Composable
fun TimingScreen(model: AppModel) {
    var job by remember { mutableStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var samples by remember { mutableStateOf(0) }
    var t by remember { mutableStateOf(0.0) }
    var meanA by remember { mutableStateOf(0.0) }
    var meanB by remember { mutableStateOf(0.0) }
    var limitNs by remember { mutableStateOf(0.0) }
    var limitFrac by remember { mutableStateOf(0.0) }
    var target by remember { mutableStateOf(0) }
    val scroll = rememberScrollState()

    LaunchedEffect(running, job) {
        if (!running || job < 0) return@LaunchedEffect
        while (running) {
            val r = withContext(Dispatchers.Default) { Core.call(Native.OP_JOB_STEP, "job=$job|budget=64") }
            runCatching {
                val o = JSONObject(r)
                samples = o.optInt("samples")
                t = o.optDouble("t", 0.0)
                meanA = o.optDouble("meanA", 0.0)
                meanB = o.optDouble("meanB", 0.0)
                limitNs = o.optDouble("limitNs", 0.0)
                limitFrac = o.optDouble("limitFrac", 0.0)
                if (o.optBoolean("done")) running = false
            }
            delay(16)
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Timing", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("Two classes of the same operation, measured and compared. The result is a detection limit, not a pass mark.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Button(enabled = !running, onClick = {
            target = model.effort.timingSamples
            val r = Core.call(Native.OP_TIMING_NEW, "samples=$target|bits=16")
            job = JSONObject(r).optInt("job", -1)
            samples = 0; t = 0.0; running = job >= 0
        }) { Text("Measure at ${model.effort.label} (${model.effort.timingSamples} samples)") }

        Panel {
            SectionTitle("Result", if (running) "measuring" else "settled")
            KeyValue("samples", "$samples / $target")
            KeyValue("mean fixed", String.format("%.1f ns", meanA))
            KeyValue("mean varying", String.format("%.1f ns", meanB))
            KeyValue("Welch t", String.format("%.2f", t))
            KeyValue("detection limit", String.format("%.2f ns (%.2f%%)", limitNs, limitFrac * 100))
        }

        HonestyCard(
            "What this number means",
            "A timing difference smaller than the detection limit could not have been seen with this " +
                "many samples, so it says nothing either way. A |t| above 4.5 means a difference was " +
                "measured, not that the code is safe. Raise the sample count to lower the limit."
        )
        HonestyCard(
            "The stub is not constant-time",
            "The reference scalar multiplication branches on bits, so a difference is expected here. " +
                "That is the method working: it detects the leak it is pointed at.",
            Violet
        )
    }
}
