package dev.simomistralii.curvelab.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.data.RunRecord
import dev.simomistralii.curvelab.share.ProofCard
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private fun when_(at: Long): String =
    SimpleDateFormat("dd MMM HH:mm:ss", Locale.US).format(Date(at))

@Composable
fun HistoryScreen(model: AppModel) {
    val context = LocalContext.current
    var selected by remember { mutableStateOf<List<String>>(emptyList()) }
    val runs = model.runs.toList()
    val scroll = rememberScrollState()

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { u -> context.contentResolver.openOutputStream(u)?.use { it.write(model.exportRuns().toByteArray()) } }
    }

    // JSON archives a run; a CSV lets it be plotted. A sheet or R opens the CSV
    // with no work, which is what a measurement is for.
    val csvLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        uri?.let { u -> context.contentResolver.openOutputStream(u)?.use { it.write(model.exportRunsCsv().toByteArray()) } }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Run history", "Historique", "سجل التشغيل"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("${runs.size} runs stored on this phone. Tap two to compare them.",
                "${runs.size} exécutions stockées sur ce téléphone. Touchez-en deux pour les comparer.",
                "${runs.size} تشغيلًا محفوظًا على هذا الهاتف. اختر اثنين للمقارنة."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        if (runs.isEmpty()) {
            HonestyCard("Nothing measured yet",
                "Run an attack and it lands here with its parameters and its measured result. " +
                    "Nothing on this screen is estimated.", Mint)
        }

        runs.take(40).forEach { r ->
            val isSel = selected.contains(r.id)
            Panel(accent = if (isSel) Mint else Ink3) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text("${r.kind.uppercase()} · ${r.bits} bit", color = Paper,
                            style = MaterialTheme.typography.titleSmall)
                        Label(when_(r.at) + " · " + r.effort)
                    }
                    TextButton(onClick = {
                        selected = when {
                            selected.contains(r.id) -> selected - r.id
                            selected.size >= 2 -> listOf(selected.last(), r.id)
                            else -> selected + r.id
                        }
                    }) { Text(if (isSel) tr("Selected", "Sélectionné", "مُحدَّد") else tr("Compare", "Comparer", "قارن")) }
                }
                Spacer(Modifier.height(4.dp))
                KeyValue(tr("ops", "opérations", "العمليات"), r.ops.toString())
                KeyValue(tr("time", "durée", "المدة"), "${r.elapsedMs} ms")
                KeyValue(tr("answer", "réponse", "الجواب"), r.found?.toString() ?: if (r.capped) tr("capped, no answer", "plafonné, sans réponse", "بلغ الحد، بلا جواب") else tr("no answer", "sans réponse", "بلا جواب"))
                Row {
                    TextButton(onClick = {
                        ProofCard.share(context, r, "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}",
                            model.lang.code)
                    }) { Text(tr("Share proof card", "Partager la fiche", "شارك بطاقة الإثبات")) }
                }
            }
        }

        if (selected.size == 2) {
            val a = runs.firstOrNull { it.id == selected[0] }
            val b = runs.firstOrNull { it.id == selected[1] }
            if (a != null && b != null) {
                Panel(accent = Violet) {
                    SectionTitle(tr("Side by side", "Côte à côte", "جنبًا إلى جنب"), "${a.kind} vs ${b.kind}")
                    KeyValue("bits", "${a.bits} vs ${b.bits}")
                    KeyValue("ops", "${a.ops} vs ${b.ops}")
                    KeyValue("time", "${a.elapsedMs} ms vs ${b.elapsedMs} ms")
                    KeyValue("ops/s", String.format("%.0f vs %.0f", a.opsPerSec, b.opsPerSec))
                    val ratio = if (b.ops == 0L) 0.0 else a.ops.toDouble() / b.ops
                    KeyValue("ratio", String.format("%.2f x", ratio))
                    if (a.bits != b.bits) {
                        Label("Different interval sizes: the ratio mostly reflects that, not the algorithms.")
                    }
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { exportLauncher.launch("curvelab-runs.json") },
                enabled = runs.isNotEmpty()) { Text(tr("Export JSON", "Exporter en JSON", "تصدير JSON")) }
            OutlinedButton(onClick = { csvLauncher.launch("curvelab-runs.csv") },
                enabled = runs.isNotEmpty()) { Text(tr("Export CSV", "Exporter en CSV", "تصدير CSV")) }
            TextButton(onClick = { model.clearRuns(); selected = emptyList() },
                enabled = runs.isNotEmpty()) { Text(tr("Clear", "Vider", "مسح"), color = Rose) }
        }
    }
}
