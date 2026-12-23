package dev.simomistralii.curvelab.ui

import androidx.compose.animation.animateContentSize
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.roundToLong

private data class Leg(
    val kind: String,
    val ops: Long = 0,
    val ms: Long = 0,
    val found: Long? = null,
    val capped: Boolean = false,
    val note: String? = null,
    val expected: Double = 0.0,
)

/** Operations a leg may use before it is skipped as too slow to watch. */
private const val OPS_BUDGET = 60_000_000.0

@Composable
fun RaceScreen(model: AppModel) {
    var bits by remember { mutableIntStateOf(24) }
    var running by remember { mutableStateOf(false) }
    var legs by remember { mutableStateOf(emptyList<Leg>()) }
    var round by remember { mutableIntStateOf(0) }
    val scroll = rememberScrollState()
    val maxBits = model.effort.maxBits
    LaunchedEffect(maxBits) { if (bits > maxBits) bits = maxBits }

    LaunchedEffect(round) {
        if (round == 0) return@LaunchedEffect
        running = true
        legs = emptyList()
        val k = (1L..1_000_000L).random()
        val results = mutableListOf<Leg>()
        for (kind in listOf("brute", "bsgs", "kangaroo")) {
            val start = System.currentTimeMillis()
            val opened = withContext(Dispatchers.Default) {
                runCatching { JSONObject(Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")) }
                    .getOrNull()
            }
            val jobId = opened?.optInt("job", -1) ?: -1
            val expected = opened?.optDouble("expected_ops", 0.0) ?: 0.0
            if (opened == null || !opened.optBoolean("ok") || jobId < 0) {
                results.add(Leg(kind, note = opened?.optString("error")
                    ?: "could not start", expected = expected))
                legs = results.toList()
                continue
            }
            // Skipping is decided by the engine's own estimate for this curve,
            // not by a bit count written into the screen.
            if (expected > OPS_BUDGET) {
                Core.call(Native.OP_JOB_CANCEL, "job=$jobId")
                results.add(Leg(kind, note = "skipped", expected = expected))
                legs = results.toList()
                continue
            }
            var ops = 0L
            var found: Long? = null
            var done = false
            while (!done) {
                val r = withContext(Dispatchers.Default) {
                    Core.call(Native.OP_JOB_STEP,
                        "job=$jobId|budget=${model.effort.burst}|ms=${model.effort.sliceMs}")
                }
                var ok = true
                runCatching {
                    val o = JSONObject(r)
                    ok = o.optBoolean("ok", true)
                    ops = o.optLong("ops")
                    if (!o.isNull("found")) found = o.optLong("found")
                    done = o.optBoolean("done")
                }
                if (!ok) break
                if (ops > OPS_BUDGET * 4) break
                delay(1)
            }
            Core.call(Native.OP_JOB_CANCEL, "job=$jobId")
            val leg = Leg(kind, ops, System.currentTimeMillis() - start, found,
                capped = !done, note = if (!done) "hit the budget" else null, expected = expected)
            results.add(leg)
            legs = results.toList()
            model.addRun(kind, bits, opened.optLong("order"), leg.ops, leg.ms, leg.found,
                model.effort.label, leg.capped)
        }
        running = false
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Race", "Course", "سباق"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("One instance, three algorithms, the same measurement method, run in sequence.",
                "Une instance, trois algorithmes, la même méthode de mesure, exécutés à la suite.",
                "حالة واحدة، ثلاث خوارزميات، طريقة قياس واحدة، تُنفَّذ بالتتابع."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("$bits bit", style = MaterialTheme.typography.titleMedium, color = Mint,
                modifier = Modifier.width(78.dp))
            Slider(
                value = bits.toFloat(),
                onValueChange = { bits = it.roundToLong().toInt() },
                valueRange = Native.MIN_BITS.toFloat()..maxBits.toFloat(),
                steps = (maxBits - Native.MIN_BITS - 1).coerceAtLeast(0),
                enabled = !running,
                modifier = Modifier.weight(1f)
            )
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Button(enabled = !running, onClick = { round += 1 }) {
                Text(if (running) tr("Running", "En cours", "جارٍ") else tr("Run the race", "Lancer la course", "ابدأ السباق"))
            }
            if (running) { LiveDot(true); Spacer(Modifier.width(4.dp)) }
        }

        val best = legs.filter { it.ops > 0 }.minOfOrNull { it.ops }
        legs.forEach { leg ->
            Panel(
                modifier = Modifier.animateContentSize(),
                accent = when {
                    leg.note != null -> Amber
                    leg.found == null -> Rose
                    else -> Mint
                }
            ) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(leg.kind.uppercase(), color = Paper, style = MaterialTheme.typography.titleSmall)
                    Text(
                        when {
                            leg.note == "skipped" -> tr(
                                "skipped: about ${humanCount(leg.expected)} operations",
                                "ignoré : environ ${humanCount(leg.expected)} opérations",
                                "متخطّى: نحو ${humanCount(leg.expected)} عملية")
                            leg.note != null -> leg.note
                            leg.found != null -> "k = ${leg.found}"
                            else -> tr("no answer", "aucune réponse", "بلا جواب")
                        },
                        color = if (leg.note != null) Amber else if (leg.found != null) Mint else Rose,
                        style = MaterialTheme.typography.labelLarge
                    )
                }
                if (leg.ops > 0) {
                    Spacer(Modifier.height(4.dp))
                    KeyValue(tr("ops", "opérations", "العمليات"), leg.ops.toString())
                    KeyValue(tr("expected", "attendu", "المتوقع"), humanCount(leg.expected))
                    KeyValue(tr("time", "temps", "الزمن"), humanSeconds(leg.ms / 1000.0))
                    KeyValue(tr("ops/s", "op/s", "عملية/ث"),
                        if (leg.ms > 0) humanCount(leg.ops * 1000.0 / leg.ms) else "—")
                    if (best != null && best > 0) {
                        KeyValue(tr("vs best", "vs meilleur", "مقابل الأفضل"),
                            String.format("%.2f x", leg.ops.toDouble() / best))
                    }
                }
            }
        }

        val done = legs.filter { it.ops > 0 && it.found != null }
        if (done.size >= 2) {
            val a = done.minByOrNull { it.ms }!!
            val b = done.maxByOrNull { it.ms }!!
            val spread = abs(a.ms - b.ms).toDouble() / max(1L, b.ms)
            Panel(accent = Violet) {
                SectionTitle(tr("Who won", "Qui gagne", "من فاز"))
                if (spread < 0.05) {
                    // Timing on an unpinned, thermally throttled phone core cannot
                    // separate two runs this close, so the screen says so instead
                    // of crowning the one that happened to be scheduled better.
                    Text(tr("Too close to call: the two fastest are within 5% of each other, which is inside " +
                            "the noise of one run on a phone. The operation counts below are exact; the times are not.",
                        "Trop serré : les deux plus rapides tiennent dans 5 %, soit dans le bruit d'une seule " +
                            "exécution sur un téléphone. Les nombres d'opérations ci-dessous sont exacts, les temps non.",
                        "النتيجة متقاربة: أسرع اثنين ضمن 5٪، وهذا داخل ضجيج تشغيل واحد على هاتف. أعداد العمليات " +
                            "أعلاه دقيقة، أما الأزمنة فلا."),
                        style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.88f))
                } else {
                    Text(tr("${a.kind.uppercase()} finished in ${humanSeconds(a.ms / 1000.0)} against " +
                            "${humanSeconds(b.ms / 1000.0)}, a gap wider than the 5% this screen will not rank inside.",
                        "${a.kind.uppercase()} finit en ${humanSeconds(a.ms / 1000.0)} contre " +
                            "${humanSeconds(b.ms / 1000.0)}, un écart plus large que les 5 % sous lesquels cet écran ne classe pas.",
                        "${a.kind.uppercase()} انتهى في ${humanSeconds(a.ms / 1000.0)} مقابل " +
                            "${humanSeconds(b.ms / 1000.0)}، وهو فارق أوسع من 5٪ التي لا تُرتَّب تحتها هذه الشاشة."),
                        style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.88f))
                }
                Spacer(Modifier.height(6.dp))
                KeyValue(tr("ops ratio", "rapport d'opérations", "نسبة العمليات"),
                    String.format("%.2f x", done.first().ops.toDouble() / done.last().ops.coerceAtLeast(1)))
            }
        }

        HonestyCard(
            tr("Same instance, same method", "Même instance, même méthode", "الحالة نفسها والطريقة نفسها"),
            tr("Every leg solves the same k on the same curve and is timed the same way. A leg whose own " +
                    "estimate is above ${humanCount(OPS_BUDGET)} operations is skipped rather than run for " +
                    "minutes, and it says so with the number. Operation counts are exact and repeatable; times " +
                    "on a phone are not, which is why two runs within 5% are not ranked.",
                "Chaque manche résout le même k sur la même courbe et est chronométrée de la même façon. Une " +
                    "manche dont l'estimation dépasse ${humanCount(OPS_BUDGET)} opérations est ignorée plutôt que " +
                    "lancée pour des minutes, et elle le dit avec le nombre. Les comptes d'opérations sont exacts " +
                    "et reproductibles ; les temps sur un téléphone ne le sont pas, d'où l'absence de classement sous 5 %.",
                "كل جولة تحلّ نفس k على نفس المنحنى وتُقاس بنفس الطريقة. والجولة التي يتجاوز تقديرها " +
                    "${humanCount(OPS_BUDGET)} عملية تُتخطّى بدل أن تعمل دقائق، وتقول ذلك بالرقم. أعداد العمليات " +
                    "دقيقة وقابلة للتكرار، أما الأزمنة على هاتف فلا، ولذلك لا يُرتَّب فارق دون 5٪.")
        )
    }
}
