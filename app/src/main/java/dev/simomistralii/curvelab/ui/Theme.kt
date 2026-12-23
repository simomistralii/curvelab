package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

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

private val Light = lightColorScheme(
    primary = Color(0xFF0E7C68),
    secondary = Color(0xFF5B4BD6),
    background = Color(0xFFF7FAFC),
    surface = Color(0xFFFFFFFF),
)

@Composable
fun CurveLabTheme(dark: Boolean = true, content: @Composable () -> Unit) {
    MaterialTheme(colorScheme = if (dark || isSystemInDarkTheme()) Dark else Light, content = content)
}
