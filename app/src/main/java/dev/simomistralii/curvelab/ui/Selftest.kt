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
import org.json.JSONObject

private data class Check(val name: String, val expected: String, val actual: String, val pass: Boolean, val status: String, val source: String)

@Composable
fun SelftestScreen(model: AppModel) {
    var checks by remember { mutableStateOf(emptyList<Check>()) }
    var passed by remember { mutableStateOf(0) }
    var total by remember { mutableStateOf(0) }
    val scroll = rememberScrollState()

    LaunchedEffect(Unit) {
        runCatching {
            val o = JSONObject(Core.call(Native.OP_SELFTEST, ""))
            passed = o.optInt("passed"); total = o.optInt("total")
            val arr = o.getJSONArray("checks")
            checks = (0 until arr.length()).map { i ->
                val c = arr.getJSONObject(i)
                Check(c.getString("name"), c.getString("expected"), c.getString("actual"),
                    c.getBoolean("pass"), c.optString("status", if (c.getBoolean("pass")) "pass" else "fail"),
                    c.getString("source"))
            }
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(tr("Selftest", "Autotest", "اختبار ذاتي"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("$passed of $total known-answer checks pass. Each result is recomputed on the device, not cached.",
                "$passed sur $total tests à réponse connue passent. Chaque résultat est recalculé sur l'appareil, pas mis en cache.",
                "$passed من $total اختبارًا بمخرجات معروفة تنجح. وكل نتيجة تُعاد حسابتها على الجهاز، لا من ذاكرة مؤقتة."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        checks.forEach { c ->
            val accent = when (c.status) { "pass" -> Mint; "limitation" -> Amber; else -> Rose }
            Panel(accent = accent) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(c.name, style = MaterialTheme.typography.titleSmall, color = Paper,
                        modifier = Modifier.weight(1f))
                    Text(
                        when (c.status) { "pass" -> tr("pass", "réussi", "ناجح"); "limitation" -> tr("not checked", "non vérifié", "غير مُتحقَّق"); else -> tr("FAIL", "ÉCHEC", "فشل") },
                        color = accent, style = MaterialTheme.typography.labelLarge)
                }
                Spacer(Modifier.height(4.dp))
                Label(tr("expected", "attendu", "المتوقع") + "  " + c.expected)
                Mono(c.actual, 11, if (c.pass) Paper.copy(alpha = 0.8f) else Rose)
                Label(tr("source", "source", "المصدر") + ": " + c.source)
            }
        }
        Label(tr("Engine", "Moteur", "المحرّك") + ": " + runCatching { org.json.JSONObject(Core.call(8, "")).optString("engine", "unknown") }.getOrDefault("unknown") + " · every check recomputed on this device")
    }
}
