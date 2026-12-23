package dev.simomistralii.curvelab.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import org.json.JSONObject

private data class Check(
    val name: String,
    val expected: String,
    val actual: String,
    val pass: Boolean,
    val status: String,
    val source: String,
)

@Composable
fun SelftestScreen(model: AppModel) {
    var checks by remember { mutableStateOf(emptyList<Check>()) }
    var raw by remember { mutableStateOf("") }
    var passed by remember { mutableIntStateOf(0) }
    var total by remember { mutableIntStateOf(0) }
    var query by remember { mutableStateOf("") }
    var only by remember { mutableStateOf("all") }
    var exported by remember { mutableStateOf<String?>(null) }

    val scroll = rememberScrollState()
    val clip = LocalClipboardManager.current
    val context = LocalContext.current

    // Resolved while we are still in a composable: the picker's callback is not
    // one, so it cannot read the language itself.
    val wroteIt = tr("Saved.", "Enregistré.", "حُفظ.")
    val didNot = tr("Could not write the file.", "Impossible d'écrire le fichier.", "تعذّرت كتابة الملف.")

    LaunchedEffect(Unit) {
        runCatching {
            raw = Core.call(Native.OP_SELFTEST, "")
            val o = JSONObject(raw)
            passed = o.optInt("passed"); total = o.optInt("total")
            val arr = o.getJSONArray("checks")
            checks = (0 until arr.length()).map { i ->
                val c = arr.getJSONObject(i)
                Check(
                    c.getString("name"), c.getString("expected"), c.getString("actual"),
                    c.getBoolean("pass"),
                    c.optString("status", if (c.getBoolean("pass")) "pass" else "fail"),
                    c.getString("source")
                )
            }
        }
    }

    // The report leaves as the core's own answer, byte for byte, rather than as
    // this screen's reading of it: a report rewritten on the way out is not
    // evidence of anything.
    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null && raw.isNotEmpty()) {
            exported = runCatching {
                context.contentResolver.openOutputStream(uri)?.use { it.write(raw.toByteArray()) }
                wroteIt
            }.getOrElse { didNot }
        }
    }

    val limitations = checks.count { it.status == "limitation" }
    val failed = checks.count { !it.pass && it.status != "limitation" }

    val shown = checks.filter { c ->
        val byStatus = when (only) {
            "pass" -> c.status == "pass"
            "limitation" -> c.status == "limitation"
            "fail" -> !c.pass && c.status != "limitation"
            else -> true
        }
        val q = query.trim().lowercase()
        byStatus && (q.isEmpty() ||
            c.name.lowercase().contains(q) ||
            c.source.lowercase().contains(q) ||
            c.expected.lowercase().contains(q))
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Text(tr("Selftest", "Autotest", "اختبار ذاتي"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(
            tr("$passed of $total known-answer checks pass. Each result is recomputed on the device, not cached.",
                "$passed sur $total tests à réponse connue passent. Chaque résultat est recalculé sur l'appareil, pas mis en cache.",
                "$passed من $total اختبارًا بمخرجات معروفة تنجح. وكل نتيجة تُعاد حسابتها على الجهاز، لا من ذاكرة مؤقتة."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
        )

        // Ninety-one checks in one scroll is a wall of text, and the two that
        // are not run are the ones worth finding. The filter counts them.
        OutlinedTextField(
            value = query, onValueChange = { query = it }, singleLine = true,
            label = { Text(tr("Search a check or a source", "Chercher un test ou une source", "ابحث عن اختبار أو مصدر")) },
            modifier = Modifier.fillMaxWidth()
        )
        ChipRow {
            FilterChip(selected = only == "all", onClick = { only = "all" }, colors = labChipColors(),
                label = { Text(tr("all ${checks.size}", "tous ${checks.size}", "الكل ${checks.size}")) })
            FilterChip(selected = only == "pass", onClick = { only = "pass" }, colors = labChipColors(),
                label = { Text(tr("pass $passed", "réussis $passed", "ناجح $passed")) })
            FilterChip(selected = only == "limitation", onClick = { only = "limitation" }, colors = labChipColors(),
                label = { Text(tr("not run $limitations", "non exécutés $limitations", "غير منفّذ $limitations")) })
            if (failed > 0) {
                FilterChip(selected = only == "fail", onClick = { only = "fail" }, colors = labChipColors(),
                    label = { Text(tr("failed $failed", "échecs $failed", "فاشل $failed")) })
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedButton(onClick = { export.launch("curvelab-selftest.json") }, enabled = raw.isNotEmpty()) {
                Text(tr("Export report", "Exporter le rapport", "صدّر التقرير"))
            }
            exported?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = Mint) }
        }

        if (shown.isEmpty() && checks.isNotEmpty()) {
            Label(tr("No check matches.", "Aucun test ne correspond.", "لا اختبار يطابق."))
        }

        shown.forEach { c ->
            val accent = when (c.status) { "pass" -> Mint; "limitation" -> Amber; else -> Rose }
            Panel(accent = accent) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Text(c.name, style = MaterialTheme.typography.titleSmall, color = Paper,
                        modifier = Modifier.weight(1f))
                    Text(
                        when (c.status) {
                            "pass" -> tr("pass", "réussi", "ناجح")
                            "limitation" -> tr("not checked", "non vérifié", "غير مُتحقَّق")
                            else -> tr("FAIL", "ÉCHEC", "فشل")
                        },
                        color = accent, style = MaterialTheme.typography.labelLarge
                    )
                }
                Spacer(Modifier.height(4.dp))
                Label(tr("expected", "attendu", "المتوقع") + "  " + c.expected)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) {
                        Ltr { Mono(c.actual, 11, if (c.pass) Paper.copy(alpha = 0.8f) else Rose) }
                    }
                    IconButton(onClick = { clip.setText(AnnotatedString(c.actual)) }) {
                        Icon(Icons.Filled.ContentCopy, tr("Copy", "Copier", "نسخ"),
                            tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
                Label(tr("source", "source", "المصدر") + ": " + c.source)
            }
        }

        Label(
            tr("Engine", "Moteur", "المحرّك") + ": " +
                runCatching { JSONObject(Core.call(Native.OP_ENGINE, "")).optString("engine", "unknown") }
                    .getOrDefault("unknown") + " · " +
                tr("every check recomputed on this device",
                    "chaque test recalculé sur cet appareil",
                    "كل اختبار يُعاد حسابه على هذا الجهاز")
        )
    }
}
