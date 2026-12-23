package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.unit.dp
import kotlin.math.log10
import kotlin.math.pow

@Composable
fun WallScreen(model: AppModel) {
    val last = model.runs.firstOrNull()
    val scroll = rememberScrollState()
    // 2^128 group operations is the honest bar for a 256-bit curve.
    val bar = 2.0.pow(128.0)
    val measured = (last?.ops ?: 0L).toDouble()

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("The wall", "Le mur", "الجدار"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("Log scale. The measured number is from your last run; the bar is 2^128.", "Échelle logarithmique. Le nombre mesuré vient de votre dernière exécution ; la barre est 2^128.", "مقياس لوغاريتمي. الرقم المقيس من آخر تشغيل لك، والعمود هو 2^128."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Canvas(Modifier.fillMaxWidth().height(200.dp).clip(RoundedCornerShape(18.dp))) {
            val w = size.width
            val h = size.height
            drawRect(Ink2)
            val left = w * 0.06f
            val right = w * 0.97f
            val base = h * 0.72f
            fun x(logv: Double) = left + (right - left) * (logv / 39.0).toFloat()

            val paint = android.graphics.Paint().apply {
                color = 0xFF7C8CA0.toInt(); textSize = 26f; isAntiAlias = true
            }
            // decade ticks
            for (e in 0..36 step 6) {
                drawLine(Ink3, Offset(x(e.toDouble()), base - 6f), Offset(x(e.toDouble()), base + 6f), strokeWidth = 2f)
                drawContext.canvas.nativeCanvas.drawText("1e$e", x(e.toDouble()) - 20f, base + 36f, paint)
            }
            drawLine(Ink3, Offset(left, base), Offset(right, base), strokeWidth = 2f)

            // 2^64 marker
            val l64 = log10(2.0.pow(64.0))
            drawLine(Amber.copy(alpha = 0.5f), Offset(x(l64), h * 0.10f), Offset(x(l64), base), strokeWidth = 2f)
            drawContext.canvas.nativeCanvas.drawText("2^64", x(l64) - 26f, h * 0.08f, paint)

            // the bar: 2^128
            val l128 = log10(bar)
            drawRect(
                color = Rose.copy(alpha = 0.35f),
                topLeft = Offset(x(l128) - 3f, h * 0.10f),
                size = androidx.compose.ui.geometry.Size((right - x(l128) + 3f).coerceAtLeast(0f), base - h * 0.10f)
            )
            drawLine(Rose, Offset(x(l128), h * 0.10f), Offset(x(l128), base), strokeWidth = 4f)
            drawContext.canvas.nativeCanvas.drawText("2^128", x(l128) - 30f, h * 0.08f, paint)

            // the measured run
            if (measured > 0) {
                val lm = log10(measured)
                drawLine(Mint, Offset(x(lm), h * 0.10f), Offset(x(lm), base), strokeWidth = 5f)
                drawContext.canvas.nativeCanvas.drawText("your run", x(lm) - 34f, base + 68f, paint)
            }
        }

        Panel {
            SectionTitle(tr("Measured, not modelled", "Mesuré, pas modélisé", "مقيس لا مُنمذج"))
            if (last == null) {
                Text("Run an attack first. This chart plots the operations it actually counted.",
                    style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f))
            } else {
                KeyValue(tr("last run", "dernière exécution", "آخر تشغيل"), "${last.kind} at ${last.bits} bits")
                KeyValue(tr("measured ops", "opérations mesurées", "العمليات المقيسة"), "${last.ops}")
                KeyValue("2^128", "3.4e38")
                val decades = if (measured > 0) log10(bar) - log10(measured) else 0.0
                KeyValue(tr("gap", "écart", "الفجوة"), String.format("%.1f", decades))
            }
        }

        HonestyCard(
            tr("What the gap means", "Ce que l'écart signifie", "ماذا تعني الفجوة"),
            "The chart uses the operations your run counted, so the distance to the bar is arithmetic, " +
                "not a claim about the future. At a billion operations per second the 2^128 bar is about " +
                "10^22 years; the run you just did finished in milliseconds because its curve is 12 to 20 bits."
        )
    }
}
