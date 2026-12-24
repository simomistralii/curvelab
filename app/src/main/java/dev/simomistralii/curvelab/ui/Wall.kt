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
        Text(tr("Log scale from 1 operation. The measured number is from your last run; the bar is 2^128.", "Échelle logarithmique à partir de 1 opération. Le nombre mesuré vient de votre dernière exécution ; la barre est 2^128.", "مقياس لوغاريتمي يبدأ من عملية واحدة. الرقم المقيس من آخر تشغيل لك، والعمود هو 2^128."),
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
                // label sits just above the axis, at the marker, so it cannot be read as 1e0
                drawContext.canvas.nativeCanvas.drawText(
                    "your run", x(lm) - 34f, base - 14f, paint
                )
                drawCircle(Mint, 7f, Offset(x(lm), base))
            }
        }

        Label(tr("The axis starts at one operation, not zero, because a log scale cannot show zero.",
                "L'axe commence à une opération, pas à zéro : une échelle log ne peut pas montrer zéro.",
                "يبدأ المحور من عملية واحدة لا من صفر، لأن المقياس اللوغاريتمي لا يُظهر الصفر."))

        Panel {
            SectionTitle(tr("Measured, not modelled", "Mesuré, pas modélisé", "مقيس لا مُنمذج"))
            if (last == null) {
                Text(tr("Run an attack first. This chart plots the operations it actually counted.",
                        "Lancez d'abord une attaque. Ce graphique trace les opérations réellement comptées.",
                        "شغّل هجومًا أولًا. هذا الرسم يضع العمليات التي عُدّت فعلًا."),
                    style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f))
            } else {
                KeyValue(tr("last run", "dernière exécution", "آخر تشغيل"), "${last.kind} at ${last.bits} bits")
                KeyValue(tr("measured ops", "opérations mesurées", "العمليات المقيسة"), "${last.ops}")
                KeyValue("2^128", "3.4e38")
                val decades = if (measured > 0) log10(bar) - log10(measured) else 0.0
                KeyValue(
                    tr("gap", "écart", "الفجوة"),
                    String.format("%.1f", decades) + " " + tr("orders of magnitude", "ordres de grandeur", "رتبة عشرية")
                )
            }
        }

        HonestyCard(
            tr("What the gap means", "Ce que l'écart signifie", "ماذا تعني الفجوة"),
            tr("The chart uses the operations your run counted, so the distance to the bar is arithmetic, " +
                    "not a claim about the future. At a billion operations per second the 2^128 bar is about " +
                    "10^22 years. Your run finished because the space it searched was small, whichever curve " +
                    "it walked: the bar is a key drawn from the whole 256-bit group, where the " +
                    "square-root methods still leave 2^128 to do.",
                "Le graphique utilise les opérations comptées par votre exécution : la distance jusqu'à la barre " +
                    "est de l'arithmétique, pas une prédiction. À un milliard d'opérations par seconde, la barre " +
                    "2^128 vaut environ 10^22 ans. Votre exécution a fini parce que l'espace fouillé était petit, " +
                    "quelle que soit la courbe parcourue : la barre représente une clé tirée du groupe de 256 bits " +
                    "entier, où les méthodes en racine carrée laissent encore 2^128 à faire.",
                "يستعمل الرسم العمليات التي عدّها تشغيلك، فالمسافة إلى العمود حساب لا تنبّؤ. وبمليار عملية في " +
                    "الثانية يساوي عمود 2^128 نحو 10^22 سنة. انتهى تشغيلك لأن الفضاء الذي فُتّش كان صغيرًا، أيًّا كان " +
                    "المنحنى: أما العمود فلمفتاح مسحوب من زمرة الـ 256 بت كاملة، حيث تترك طرق الجذر التربيعي 2^128 عملية.")
        )
    }
}
