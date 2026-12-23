package dev.simomistralii.curvelab.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

val Ink = Color(0xFF0B0F14)
val Ink2 = Color(0xFF121822)
val Ink3 = Color(0xFF1B2430)
val Mint = Color(0xFF3DE0C0)
val Violet = Color(0xFF9B8CFF)
val Amber = Color(0xFFFFC46B)
val Rose = Color(0xFFFF7A90)
val Paper = Color(0xFFEDF2F7)

private val Dark = darkColorScheme(
    primary = Mint,
    onPrimary = Ink,
    secondary = Violet,
    onSecondary = Ink,
    tertiary = Amber,
    background = Ink,
    onBackground = Paper,
    surface = Ink2,
    onSurface = Paper,
    surfaceVariant = Ink3,
    onSurfaceVariant = Color(0xFF9FB0C3),
    error = Rose,
)

// Light palette. Contrast checked against WCAG AA: body 17.1:1, primary 5.1:1,
// secondary 6.1:1 on white, secondary text 4.6:1 on the surface tint.
private val Light = lightColorScheme(
    primary = Color(0xFF0E7C68),
    onPrimary = Color(0xFFFFFFFF),
    secondary = Color(0xFF5B4BD6),
    onSecondary = Color(0xFFFFFFFF),
    background = Color(0xFFF7FAFC),
    onBackground = Color(0xFF101820),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF101820),
    surfaceVariant = Color(0xFFE6EDF3),
    onSurfaceVariant = Color(0xFF4A5A6A),
    error = Color(0xFFB3261E),
)

@Composable
fun CurveLabTheme(dark: Boolean = true, content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (dark) Dark else Light, content = content)
}

/** Surface colours that follow the theme instead of being hardcoded dark. */
@Composable
fun panelColor(): Color = if (MaterialTheme.colorScheme.background.luminance() > 0.5f)
    MaterialTheme.colorScheme.surfaceVariant else Ink2

@Composable
fun inkColor(): Color = if (MaterialTheme.colorScheme.background.luminance() > 0.5f)
    MaterialTheme.colorScheme.background else Ink
