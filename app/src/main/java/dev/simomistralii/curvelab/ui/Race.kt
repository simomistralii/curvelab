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

private data class Leg(
    val kind: String,
    val ops: Long = 0,
    val ms: Long = 0,
    val found: Long? = null,
    val capped: Boolean = false,
    val note: String? = null,
)

@Composable
fun RaceScreen(model: AppModel) {
    var bits by remember { mutableIntStateOf(16) }
    var running by remember { mutableStateOf(false) }
    var legs by remember { mutableStateOf(emptyList<Leg>()) }
    var instance by remember { mutableStateOf<Long?>(null) }
    val scroll = rememberScrollState()

    fun runAll() {
        running = true
        legs = emptyList()
    }

    LaunchedEffect(running, instance) {
        if (!running) return@LaunchedEffect
        val k = (1..1000).random().toLong()
        instance = k
        val order = withContext(Dispatchers.Default) {
            runCatching {
                JSONObject(Core.call(Native.OP_JOB_NEW, "kind=bsgs|bits=$bits|k=$k")).optLong("order")
            }.getOrDefault(0L)
        }
        // Cancel the probe job; the race makes its own.
        val results = mutableListOf<Leg>()
        for (kind in listOf("brute", "bsgs", "kangaroo")) {
            // Be honest about a cap instead of dropping the leg silently.
            val cappedForBrute = kind == "brute" && bits > 18
            if (cappedForBrute) {
                results.add(Leg(kind, note = "skipped: brute force above 18 bits is not run on a phone"))
                legs = results.toList()
                continue
            }
            val start = System.currentTimeMillis()
            val jobId = withContext(Dispatchers.Default) {
                runCatching {
                    JSONObject(Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")).optInt("job", -1)
                }.getOrDefault(-1)
            }
            if (jobId < 0) {
                results.add(Leg(kind, note = "could not start"))
                legs = results.toList()
                continue
            }
            var ops = 0L
            var found: Long? = null
            var done = false
            var guard = 0
            while (!done && guard < 200000) {
                val r = withContext(Dispatchers.Default) {
                    Core.call(Native.OP_JOB_STEP, "job=$jobId|budget=${48 * model.effort.threads}")
                }
                runCatching {
                    val o = JSONObject(r)
                    ops = o.optLong("ops")
                    if (!o.isNull("found")) found = o.optLong("found")
                    done = o.optBoolean("done")
                }
                guard++
                delay(1)
            }
            Core.call(Native.OP_JOB_CANCEL, "job=$jobId")
            val leg = Leg(kind, ops, System.currentTimeMillis() - start, found,
                capped = !done, note = if (!done) "hit the step cap" else null)
            results.add(leg)
            legs = results.toList()
            model.addRun(kind, bits, order, leg.ops, leg.ms, leg.found, model.effort.label, leg.capped)
        }
        running = false
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Race", "Course", "سباق"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("One instance, three algorithms, the same measurement method, run in sequence.", "Une instance, trois algorithmes, la même méthode de mesure, exécutés à la suite.", "حالة واحدة، ثلاث خوارزميات، طريقة قياس واحدة، تُنفَّذ بالتتابع."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(12, 14, 16, 18, 20).forEach { b ->
                FilterChip(selected = bits == b, onClick = { bits = b }, enabled = b <= model.effort.maxBits,
                    label = { Text("$b bit") })
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !running, onClick = { runAll() }) { Text(if (running) tr("Running", "En cours", "جارٍ") else tr("Run the race", "Lancer la course", "ابدأ السباق")) }
        }

        val best = legs.filter { it.ops > 0 }.minOfOrNull { it.ops }
        legs.forEach { leg ->
            Panel(accent = when {
                leg.note != null -> Amber
                leg.found == null -> Rose
                else -> Mint
            }) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(leg.kind.uppercase(), color = Paper, style = MaterialTheme.typography.titleSmall)
                    Text(leg.note ?: if (leg.found != null) "k = ${leg.found}" else "no answer",
                        color = if (leg.note != null) Amber else if (leg.found != null) Mint else Rose,
                        style = MaterialTheme.typography.labelLarge)
                }
                if (leg.ops > 0) {
                    Spacer(Modifier.height(4.dp))
                    KeyValue("ops", leg.ops.toString())
                    KeyValue("time", "${leg.ms} ms")
                    KeyValue("ops/s", String.format("%.0f", if (leg.ms > 0) leg.ops * 1000.0 / leg.ms else 0.0))
                    if (best != null) KeyValue("vs best", String.format("%.2f x", leg.ops.toDouble() / best))
                }
            }
        }

        if (legs.size >= 2) {
            val done = legs.filter { it.ops > 0 }
            if (done.size >= 2) {
                Panel(accent = Violet) {
                    SectionTitle(tr("Ratio", "Rapport", "النسبة"), "${done.first().kind} vs ${done.last().kind}")
                    KeyValue(tr("ops ratio", "rapport d'opérations", "نسبة العمليات"), String.format("%.2f x", done.first().ops.toDouble() / done.last().ops))
                    KeyValue(tr("time ratio", "rapport de durée", "نسبة الزمن"), String.format("%.2f x", done.first().ms.toDouble() / done.last().ms.coerceAtLeast(1)))
                }
            }
        }

        HonestyCard(
            tr("Same instance, same method", "Même instance, même méthode", "الحالة نفسها والطريقة نفسها"),
            "Every leg solves the same k on the same curve, and each is timed the same way. " +
                "Brute force is skipped above 18 bits rather than run for minutes; when a leg hits its cap " +
                "it says so instead of disappearing. A leg that finds nothing is shown as finding nothing."
        )
    }
}
