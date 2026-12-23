package dev.simomistralii.curvelab.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import kotlinx.coroutines.delay
import org.json.JSONObject

private data class Step(
    val op: String,
    val bit: Int,
    val from: Pair<Int, Int>?,
    val to: Pair<Int, Int>?,
    val accum: Pair<Int, Int>?,
)

private fun parseTrace(json: String): List<Step> {
    val o = JSONObject(json)
    val arr = o.optJSONArray("steps") ?: return emptyList()
    fun pt(a: org.json.JSONArray?): Pair<Int, Int>? =
        if (a == null || a.isNull(0)) null else Pair(a.getInt(0), a.getInt(1))
    return (0 until arr.length()).map { i ->
        val s = arr.getJSONObject(i)
        Step(s.getString("op"), s.getInt("bit"), pt(s.optJSONArray("from")),
            pt(s.optJSONArray("to")), pt(s.optJSONArray("accum")))
    }
}

/** Fallback only: the live values come from op 2, which reports the curve. */
private const val MOD_FALLBACK = 97

@Composable
fun VisualiserScreen(model: AppModel, initialStep: Int = -1) {
    var k by remember { mutableIntStateOf(13) }
    var steps by remember { mutableStateOf(emptyList<Step>()) }
    var idx by remember { mutableIntStateOf(initialStep) }
    var playing by remember { mutableStateOf(false) }

    // The curve is described by the core rather than written out again here, so
    // the label and the axes cannot drift from the points being drawn.
    val curve = remember {
        runCatching { JSONObject(Core.call(Native.OP_POINTS, "")) }.getOrNull()
    }
    val points = remember(curve) {
        runCatching {
            val a = curve!!.getJSONArray("points")
            (0 until a.length()).map { Pair(a.getJSONArray(it).getInt(0), a.getJSONArray(it).getInt(1)) }
        }.getOrDefault(emptyList())
    }
    val MOD = curve?.optInt("p", MOD_FALLBACK) ?: MOD_FALLBACK
    val equation = curve?.optString("equation").orEmpty().ifBlank { "y^2 = x^3 + 7 mod $MOD" }
    val curveOrder = curve?.optLong("order", 0L) ?: 0L

    LaunchedEffect(k) {
        steps = runCatching { parseTrace(Core.call(Native.OP_TRACE, "k=$k")) }.getOrDefault(emptyList())
        idx = initialStep.coerceAtMost(steps.size - 1)
        playing = false
    }
    LaunchedEffect(playing) {
        if (!playing) return@LaunchedEffect
        while (playing && idx < steps.size - 1) {
            delay(420)
            idx += 1
        }
        if (idx >= steps.size - 1) playing = false
    }

    val glow by animateFloatAsState(if (playing) 1f else 0.55f, tween(600))
    val current = steps.getOrNull(idx)

    Column(Modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Scalar multiplication", "Multiplication scalaire", "الضرب القياسي"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("$equation, order $curveOrder. Every doubling and addition, in order.",
                "$equation, ordre $curveOrder. Chaque doublement et chaque addition, dans l'ordre.",
                "$equation، الرتبة $curveOrder. كل مضاعفة وجمع، بالترتيب."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Canvas(Modifier.fillMaxWidth().height(300.dp).clip(RoundedCornerShape(18.dp))) {
            val w = size.width
            val h = size.height
            val left = w * 0.11f
            val bottom = h * 0.90f
            val top = h * 0.06f
            val right = w * 0.97f
            drawRect(Ink2)

            fun px(v: Int) = left + (right - left) * v / (MOD - 1f)
            fun py(v: Int) = bottom - (bottom - top) * v / (MOD - 1f)

            // axes
            drawLine(Ink3, Offset(left, top), Offset(left, bottom), strokeWidth = 2f)
            drawLine(Ink3, Offset(left, bottom), Offset(right, bottom), strokeWidth = 2f)
            val labelPaint = android.graphics.Paint().apply {
                color = 0xFF7C8CA0.toInt(); textSize = 26f; isAntiAlias = true
            }
            val axisPaint = android.graphics.Paint().apply {
                color = 0xFF9FB0C3.toInt(); textSize = 30f; isAntiAlias = true
            }
            for (t in intArrayOf(0, 24, 48, 72, 96)) {
                drawLine(Ink3, Offset(px(t), bottom), Offset(px(t), bottom + 8f), strokeWidth = 2f)
                drawLine(Ink3, Offset(left - 8f, py(t)), Offset(left, py(t)), strokeWidth = 2f)
                drawContext.canvas.nativeCanvas.drawText("$t", px(t) - 12f, bottom + 38f, labelPaint)
                drawContext.canvas.nativeCanvas.drawText("$t", 8f, py(t) + 9f, labelPaint)
            }
            drawContext.canvas.nativeCanvas.drawText("x", right - 20f, bottom + 64f, axisPaint)
            drawContext.canvas.nativeCanvas.drawText("y", left - 46f, top + 12f, axisPaint)

            // the curve itself
            points.forEach { p -> drawCircle(Mint.copy(alpha = 0.22f), 3.5f, Offset(px(p.first), py(p.second))) }

            // trail of points already visited, so the build-up is legible
            for (i in 0..idx) {
                val s = steps.getOrNull(i) ?: continue
                val acc = s.accum ?: continue
                drawCircle(Mint.copy(alpha = 0.45f), 5.5f, Offset(px(acc.first), py(acc.second)))
            }
            // the accumulator after the current step
            current?.accum?.let {
                drawCircle(Paper.copy(alpha = 0.9f), 7f, Offset(px(it.first), py(it.second)),
                    style = Stroke(width = 2.5f))
            }
            // the two points being combined
            current?.from?.let { drawCircle(Violet, 8f, Offset(px(it.first), py(it.second))) }
            current?.to?.let {
                drawCircle(Amber.copy(alpha = glow), 10f, Offset(px(it.first), py(it.second)))
                drawCircle(Amber, 10f, Offset(px(it.first), py(it.second)), style = Stroke(width = 2.5f))
            }
            current?.from?.let { f ->
                current.to?.let { t ->
                    drawLine(Violet.copy(alpha = 0.6f), Offset(px(f.first), py(f.second)),
                        Offset(px(t.first), py(t.second)), strokeWidth = 3f)
                }
            }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("k = $k", color = Paper, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.width(12.dp))
            Slider(value = k.toFloat(), onValueChange = { k = it.toInt().coerceAtLeast(1) },
                valueRange = 1f..60f, modifier = Modifier.weight(1f))
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { playing = !playing }) { Text(if (playing) tr("Pause", "Pause", "إيقاف مؤقت") else tr("Play", "Lecture", "تشغيل")) }
            OutlinedButton(onClick = { idx = -1; playing = false }) { Text(tr("Reset", "Réinitialiser", "إعادة")) }
            OutlinedButton(onClick = { idx = (idx + 1).coerceAtMost(steps.size - 1) }) { Text(tr("Step", "Pas à pas", "خطوة")) }
        }

        Panel {
            SectionTitle(
                when {
                    current == null -> tr("Ready", "Prêt", "جاهز")
                    current.op == "double" -> tr("Doubling", "Doublement", "مضاعفة")
                    current.op == "add" -> tr("Adding", "Addition", "جمع")
                    else -> tr("Starting", "Départ", "البداية")
                },
                "${idx + 1} / ${steps.size}"
            )
            if (current == null) {
                Text("Press Play to watch $k·G build up. Violet is the point being combined, " +
                    "amber is the result, the ring is the accumulator so far.",
                    style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f))
            } else {
                KeyValue(tr("bit", "bit", "البت"), "${current.bit}")
                KeyValue(tr("from", "de", "من"), current.from?.let { "(${it.first}, ${it.second})" } ?: "infinity")
                KeyValue(tr("to", "vers", "إلى"), current.to?.let { "(${it.first}, ${it.second})" } ?: "infinity")
                KeyValue(tr("accumulator", "accumulateur", "المُجمِّع"), current.accum?.let { "(${it.first}, ${it.second})" } ?: "infinity")
            }
        }

        // step log: the build-up in words, newest first
        Panel {
            SectionTitle(tr("Step log", "Journal des étapes", "سجل الخطوات"), if (idx < 0) tr("nothing yet", "rien encore", "لا شيء بعد") else "${idx + 1}")
            val from = (idx downTo maxOf(0, idx - 5)).toList()
            if (from.isEmpty() || idx < 0) {
                Text(tr("Each row appears as it is computed.", "Chaque ligne apparaît au fur et à mesure.", "كل سطر يظهر عند حسابه."),
                    style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            } else {
                from.forEach { i ->
                    val s = steps.getOrNull(i) ?: return@forEach
                    val verb = when (s.op) { "double" -> "double"; "add" -> "add  "; else -> "start" }
                    Mono(
                        "%2d  %s  bit %d   %s -> %s".format(
                            i + 1, verb, s.bit,
                            s.from?.let { "(${it.first},${it.second})" } ?: "inf",
                            s.to?.let { "(${it.first},${it.second})" } ?: "inf"
                        ),
                        11,
                        if (i == idx) Amber else Paper.copy(alpha = 0.72f)
                    )
                }
            }
        }
    }
}
