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
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import org.json.JSONObject
import kotlinx.coroutines.delay

private data class Step(val op: String, val bit: Int, val from: Pair<Int, Int>?, val to: Pair<Int, Int>?, val accum: Pair<Int, Int>?)

private fun parseTrace(json: String): List<Step> {
    val o = JSONObject(json)
    val arr = o.optJSONArray("steps") ?: return emptyList()
    fun pt(a: org.json.JSONArray?): Pair<Int, Int>? =
        if (a == null || a.isNull(0)) null else Pair(a.getInt(0), a.getInt(1))
    return (0 until arr.length()).map { i ->
        val s = arr.getJSONObject(i)
        Step(s.getString("op"), s.getInt("bit"), pt(s.optJSONArray("from")), pt(s.optJSONArray("to")), pt(s.optJSONArray("accum")))
    }
}

@Composable
fun VisualiserScreen(model: AppModel) {
    var k by remember { mutableStateOf(13) }
    var steps by remember { mutableStateOf(emptyList<Step>()) }
    var idx by remember { mutableStateOf(-1) }
    var playing by remember { mutableStateOf(false) }
    val points = remember {
        runCatching {
            val o = JSONObject(Core.call(Native.OP_POINTS, ""))
            val a = o.getJSONArray("points")
            (0 until a.length()).map { Pair(a.getJSONArray(it).getInt(0), a.getJSONArray(it).getInt(1)) }
        }.getOrDefault(emptyList())
    }

    LaunchedEffect(k) {
        steps = runCatching { parseTrace(Core.call(Native.OP_TRACE, "k=$k")) }.getOrDefault(emptyList())
        idx = -1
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

    Column(Modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("Scalar multiplication", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("y² = x³ + 2x + 3 mod 97, computed one doubling or addition at a time.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Canvas(
            Modifier.fillMaxWidth().height(260.dp).clip(RoundedCornerShape(18.dp))
        ) {
            val w = size.width
            val h = size.height
            drawRect(Ink2)
            // grid
            for (i in 1..9) {
                val x = w * i / 10f
                drawLine(Ink3, Offset(x, 0f), Offset(x, h), strokeWidth = 1f)
                val y = h * i / 10f
                drawLine(Ink3, Offset(0f, y), Offset(w, y), strokeWidth = 1f)
            }
            fun pos(p: Pair<Int, Int>): Offset =
                Offset(w * p.first / 96f * 0.94f + w * 0.03f, h * 0.94f - h * p.second / 96f * 0.88f)
            points.forEach { p -> drawCircle(Mint.copy(alpha = 0.28f), 3f, pos(p)) }

            val current = steps.getOrNull(idx)
            current?.from?.let { drawCircle(Violet.copy(alpha = 0.9f), 7f, pos(it)) }
            current?.to?.let {
                drawCircle(Amber.copy(alpha = glow), 9f, pos(it))
                drawCircle(Amber, 9f, pos(it), style = Stroke(width = 2f))
            }
            current?.from?.let { f ->
                current.to?.let { t -> drawLine(Violet.copy(alpha = 0.55f), pos(f), pos(t), strokeWidth = 2.5f) }
            }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("k = $k", color = Paper, style = MaterialTheme.typography.titleMedium)
            Spacer(Modifier.width(12.dp))
            Slider(value = k.toFloat(), onValueChange = { k = it.toInt().coerceAtLeast(1) },
                valueRange = 1f..60f, modifier = Modifier.weight(1f))
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { playing = !playing }) { Text(if (playing) "Pause" else "Play") }
            OutlinedButton(onClick = { idx = -1 }) { Text("Reset") }
            OutlinedButton(onClick = { idx = (idx + 1).coerceAtMost(steps.size - 1) }) { Text("Step") }
        }

        val cur = steps.getOrNull(idx)
        Panel {
            SectionTitle(if (cur == null) "Ready" else cur.op, "${idx + 1} / ${steps.size}")
            if (cur == null) {
                Text("Press Play to watch ${k}·G build up from doublings and additions.",
                    style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.8f))
            } else {
                KeyValue("operation", cur.op + " at bit " + cur.bit)
                KeyValue("from", cur.from?.let { "(${it.first}, ${it.second})" } ?: "infinity")
                KeyValue("to", cur.to?.let { "(${it.first}, ${it.second})" } ?: "infinity")
                KeyValue("accumulator", cur.accum?.let { "(${it.first}, ${it.second})" } ?: "infinity")
            }
        }
    }
}
