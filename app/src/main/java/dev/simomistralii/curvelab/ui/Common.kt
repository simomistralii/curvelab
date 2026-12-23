package dev.simomistralii.curvelab.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Icon
import androidx.compose.material3.SelectableChipColors
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.log10
import kotlin.math.pow

/**
 * A panel. The accent is drawn as a hairline and a tint along the top edge: it
 * was a parameter that every screen passed and nothing used, so a panel marked
 * Rose for a failure looked exactly like one marked Mint for a result. The
 * surface follows the theme, so the light theme is not a dark card on a white
 * page.
 */
@Composable
fun Panel(modifier: Modifier = Modifier, accent: Color = Mint, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(20.dp))
            .background(panelColor())
            .border(1.dp, accent.copy(alpha = 0.22f), RoundedCornerShape(20.dp))
            .background(
                Brush.verticalGradient(
                    0f to accent.copy(alpha = 0.10f),
                    0.35f to Color.Transparent,
                )
            )
            .padding(16.dp),
        content = content
    )
}

/**
 * The head of a screen: a tinted mark, the name, and the one line that says
 * what the screen is for.
 *
 * Every screen opened with two unadorned lines of text, which is why the app
 * read as a wall of paragraphs with no landmarks. The mark gives each screen a
 * fixed point and a colour, and it animates in once so arriving somewhere feels
 * like arriving.
 */
@Composable
fun ScreenHeader(
    icon: ImageVector,
    title: String,
    subtitle: String? = null,
    accent: Color = Mint,
) {
    var shown by remember { mutableStateOf(false) }
    LaunchedEffect(Unit) { shown = true }
    val lift by animateFloatAsState(
        if (shown) 1f else 0f, tween(320, easing = FastOutSlowInEasing), label = "header"
    )
    Column(Modifier.fillMaxWidth().graphicsLayer { alpha = lift }) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(
                Modifier
                    .size(42.dp)
                    .graphicsLayer {
                        scaleX = 0.88f + 0.12f * lift
                        scaleY = 0.88f + 0.12f * lift
                    }
                    .clip(RoundedCornerShape(13.dp))
                    .background(
                        Brush.linearGradient(
                            listOf(accent.copy(alpha = 0.26f), accent.copy(alpha = 0.08f))
                        )
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(icon, null, tint = accent, modifier = Modifier.size(22.dp))
            }
            Spacer(Modifier.width(12.dp))
            Text(title, style = MaterialTheme.typography.headlineSmall,
                color = MaterialTheme.colorScheme.onBackground)
        }
        if (subtitle != null) {
            Spacer(Modifier.height(6.dp))
            Text(subtitle, style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/**
 * A row of chips that wraps.
 *
 * A plain Row of four chips ran off the right edge on a 411 dp screen: the last
 * one broke its label across two lines and still overflowed. French and Arabic
 * labels are longer than the English ones they were laid out against, so the
 * wrapping is the fix rather than shorter words.
 */
// The content takes no FlowRowScope on purpose: a receiver from an experimental
// API would appear in this function's signature and every caller would need the
// opt-in too, which is how the first attempt failed to compile. No chip row
// needs the scope's weights or alignments.
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ChipRow(label: String? = null, content: @Composable () -> Unit) {
    if (label != null) {
        Label(label)
        Spacer(Modifier.height(2.dp))
    }
    FlowRow(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) { content() }
}

/**
 * Chip colours from this app's palette. The Material default picks the theme's
 * secondary container for a selected chip, which came out a dull mauve beside
 * the mint and violet everything else uses.
 */
@Composable
fun labChipColors(): SelectableChipColors = FilterChipDefaults.filterChipColors(
    selectedContainerColor = Mint.copy(alpha = 0.18f),
    selectedLabelColor = Mint,
    selectedLeadingIconColor = Mint,
)

/**
 * Hex, an address or an extended key read left to right even when the interface
 * is right to left: in Arabic the Script screen put the tail of a scriptPubKey
 * at the right-hand end of the second line, which is not how anyone reads one.
 */
@Composable
fun ltrFieldStyle(): TextStyle =
    LocalTextStyle.current.copy(textDirection = TextDirection.Ltr)

@Composable
fun SectionTitle(text: String, trailing: String? = null) {
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
        Text(text, style = MaterialTheme.typography.titleMedium, color = MaterialTheme.colorScheme.onSurface)
        if (trailing != null) {
            Text(trailing, style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.primary)
        }
    }
    Spacer(Modifier.height(6.dp))
}

@Composable
fun Mono(text: String, size: Int = 12, color: Color = MaterialTheme.colorScheme.onSurface) {
    Text(text, fontFamily = FontFamily.Monospace, fontSize = size.sp, color = color)
}

@Composable
fun Label(text: String, color: Color = MaterialTheme.colorScheme.onSurfaceVariant) {
    Text(text, style = MaterialTheme.typography.labelMedium, color = color)
}

@Composable
fun KeyValue(k: String, v: String) {
    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        Text(k, modifier = Modifier.width(96.dp), style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
        // Figures are the point of this app, so they get the monospace face: a
        // digit keeps its column when the number changes under your eyes.
        Text(v, fontFamily = FontFamily.Monospace, fontSize = 13.sp,
            color = MaterialTheme.colorScheme.onSurface, fontWeight = FontWeight.Medium)
    }
}

@Composable
fun HonestyCard(title: String, body: String, accent: Color = Amber) {
    Column(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(16.dp))
            .background(accent.copy(alpha = 0.12f))
            .border(1.dp, accent.copy(alpha = 0.25f), RoundedCornerShape(16.dp))
            .padding(14.dp)
    ) {
        Text(title, style = MaterialTheme.typography.titleSmall, color = accent)
        Spacer(Modifier.height(4.dp))
        Text(body, style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.88f))
    }
}

/** A dot that pulses while something is working, next to a line of text. */
@Composable
fun LiveDot(active: Boolean, color: Color = Mint) {
    val alpha by animateFloatAsState(if (active) 1f else 0.25f, tween(500), label = "dot")
    val c by animateColorAsState(if (active) color else color.copy(alpha = 0.3f), tween(500), label = "dotc")
    Box(
        Modifier
            .size(9.dp)
            .clip(RoundedCornerShape(50))
            .background(c.copy(alpha = alpha))
    )
}

// ---------------------------------------------------------------------------
// Figures. Every screen printed raw counts, so 41,407,238 operations and
// 1,392,741 looked alike at a glance. These keep the exact number available in
// the row beside them and make the magnitude readable.
// ---------------------------------------------------------------------------

/** 1234567 -> "1.23 M", 4.1e9 -> "4.14 G", 2e40 -> "2.0e40". */
fun humanCount(x: Double): String {
    if (x.isNaN() || x <= 0) return "0"
    if (x < 1000) return x.roundToLongSafe().toString()
    val units = listOf("k", "M", "G", "T", "P", "E")
    var v = x
    var i = -1
    while (v >= 1000 && i < units.lastIndex) { v /= 1000.0; i++ }
    if (v >= 1000) {
        val e = floor(log10(x)).toInt()
        return String.format("%.1fe%d", x / 10.0.pow(e.toDouble()), e)
    }
    return String.format(if (v < 10) "%.2f %s" else "%.0f %s", v, units[i])
}

fun humanBytes(bytes: Long): String = when {
    bytes <= 0 -> "0"
    bytes < 1024 -> "$bytes B"
    bytes < 1024 * 1024 -> String.format("%.0f KB", bytes / 1024.0)
    bytes < 1024L * 1024 * 1024 -> String.format("%.1f MB", bytes / 1048576.0)
    else -> String.format("%.1f GB", bytes / 1073741824.0)
}

/** Seconds as something a person reads: "0.4 s", "7 min", "2.3 h", "1.1e6 y". */
fun humanSeconds(s: Double): String {
    if (s.isNaN() || s < 0) return "—"
    return when {
        s < 1 -> String.format("%.0f ms", s * 1000)
        s < 90 -> String.format("%.1f s", s)
        s < 5400 -> String.format("%.0f min", s / 60)
        s < 172800 -> String.format("%.1f h", s / 3600)
        s < 3.15e9 -> String.format("%.1f d", s / 86400)
        else -> {
            val years = s / 3.1557e7
            if (years < 1e4) String.format("%.0f y", years)
            else {
                val e = floor(log10(years)).toInt()
                String.format("%.1fe%d y", years / 10.0.pow(e.toDouble()), e)
            }
        }
    }
}

private fun Double.roundToLongSafe(): Long =
    if (abs(this) >= Long.MAX_VALUE.toDouble()) Long.MAX_VALUE else Math.round(this)
