package dev.simomistralii.curvelab.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.runtime.CompositionLocalProvider

enum class Lang(val code: String, val label: String) {
    EN("en", "English"),
    FR("fr", "Français"),
    AR("ar", "العربية"),
}

/**
 * Every user-facing string is written in all three languages at the point of
 * use, so a missing translation is a compile error rather than a blank line.
 * Arabic is written as Arabic, not as English word order in Arabic letters.
 */
val LocalLang = compositionLocalOf { Lang.EN }

@Composable
fun tr(en: String, fr: String, ar: String): String = when (LocalLang.current) {
    Lang.EN -> en
    Lang.FR -> fr
    Lang.AR -> ar
}

/** Wraps content in the right reading direction, and keeps numbers LTR. */
@Composable
fun DirectionalContent(lang: Lang, content: @Composable () -> Unit) {
    val dir = if (lang == Lang.AR) LayoutDirection.Rtl else LayoutDirection.Ltr
    CompositionLocalProvider(LocalLang provides lang, LocalLayoutDirection provides dir) {
        content()
    }
}

/** Addresses, hashes and hex stay left-to-right even in Arabic. */
@Composable
fun Ltr(content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalLayoutDirection provides LayoutDirection.Ltr) { content() }
}

var currentLang by mutableStateOf(Lang.EN)
