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
fun AttacksScreen(model: AppModel) {
    var kind by remember { mutableStateOf("bsgs") }
    var bits by remember { mutableIntStateOf(16) }
    var job by remember { mutableStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var ops by remember { mutableStateOf(0) }
    var table by remember { mutableStateOf(0) }
    var found by remember { mutableStateOf<Long?>(null) }
    var order by remember { mutableStateOf(0L) }
    var elapsed by remember { mutableStateOf(0L) }
    var theory by remember { mutableStateOf(0.0) }
    val scroll = rememberScrollState()

    LaunchedEffect(running, job) {
        if (!running || job < 0) return@LaunchedEffect
        val start = System.currentTimeMillis()
        while (running) {
            val r = withContext(Dispatchers.Default) {
                Core.call(Native.OP_JOB_STEP, "job=$job|budget=${48 * model.effort.threads}")
            }
            runCatching {
                val o = JSONObject(r)
                ops = o.optInt("ops")
                table = o.optInt("table")
                if (!o.isNull("found")) found = o.optLong("found")
                elapsed = System.currentTimeMillis() - start
                if (o.optBoolean("done")) {
                    running = false
                    model.addRun(kind, bits, order, ops.toLong(), System.currentTimeMillis() - start,
                        found, model.effort.label, found == null)
                }
            }
            delay(16)
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Toy attacks", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("On curves small enough to finish. Measured, not estimated.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = kind == "brute", onClick = { kind = "brute" }, label = { Text("Brute") })
            FilterChip(selected = kind == "bsgs", onClick = { kind = "bsgs" }, label = { Text("BSGS") })
            FilterChip(selected = kind == "kangaroo", onClick = { kind = "kangaroo" }, label = { Text("Kangaroo") })
        }
        Text("Interval size", style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(12, 14, 16, 18, 20).forEach { b ->
                FilterChip(
                    selected = bits == b,
                    onClick = { bits = b },
                    enabled = b <= model.effort.maxBits,
                    label = { Text("$b bit") }
                )
            }
        }
        Label("Cap at ${model.effort.maxBits} bits at ${model.effort.label} effort")

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !running, onClick = {
                val k = (1..1000).random().toLong()
                val r = Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
                val o = JSONObject(r)
                job = o.optInt("job", -1)
                order = o.optLong("order")
                ops = 0; table = 0; found = null; elapsed = 0
                theory = 2.0 * Math.sqrt(order.toDouble())
                running = job >= 0
            }) { Text("Run") }
            OutlinedButton(enabled = running, onClick = {
                running = false
                if (job >= 0) Core.call(Native.OP_JOB_CANCEL, "job=$job")
            }) { Text("Stop") }
        }

        Panel {
            SectionTitle("Measured", if (job >= 0) "$ops group ops" else "not started")
            val started = job >= 0
            KeyValue("curve order", if (started) order.toString() else "—")
            KeyValue("theory 2·sqrt(n)", if (started) String.format("%.0f", theory) else "—")
            KeyValue("table", if (started) table.toString() else "—")
            KeyValue("elapsed", if (started) "$elapsed ms" else "—")
            KeyValue("found k", found?.toString() ?: if (running) "searching" else if (job >= 0) "not found" else "—")
        }

        HonestyCard(
            "This cannot touch a real key",
            "A 256-bit curve needs about 2^128 group operations. At a billion per second that is " +
                "longer than the age of the universe, so no amount of phone, GPU or patience closes it. " +
                "These attacks finish here only because the curves are 12 to 20 bits."
        )
        HonestyCard(
            "Why the GPU is not used",
            "Sequential big-integer work is the wrong shape for a GPU: each step depends on the last, " +
                "so thousands of shader cores would sit idle. The GPU here draws the interface only.",
            Violet
        )
    }
}
