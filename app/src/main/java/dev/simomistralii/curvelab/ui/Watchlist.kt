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
import dev.simomistralii.curvelab.data.AddressInfo
import dev.simomistralii.curvelab.data.WatchEntry

@Composable
fun WatchlistScreen(model: AppModel) {
    val context = LocalContext.current
    var editing by remember { mutableStateOf<WatchEntry?>(null) }
    var editName by remember { mutableStateOf("") }
    val scroll = rememberScrollState()
    val infos = remember(model.watchlist.size, model.watchlist.toList()) {
        model.watchlist.associate { it.address to model.inspect(it.address) }
    }

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        uri?.let { u -> context.contentResolver.openOutputStream(u)?.use { it.write(model.exportTo().toByteArray()) } }
    }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        uri?.let { u ->
            context.contentResolver.openInputStream(u)?.use { stream ->
                model.importFrom(stream.readBytes().decodeToString())
            }
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Watchlist", "Liste de suivi", "قائمة المراقبة"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("${model.watchlist.size} addresses, stored on this phone only.",
                "${model.watchlist.size} adresses, stockées sur ce téléphone uniquement.",
                "${model.watchlist.size} عنوانًا، محفوظة على هذا الهاتف وحده."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        if (model.watchlist.isEmpty()) {
            HonestyCard(tr("Empty", "Vide", "فارغة"),
                tr("Add an address from the inspector. Nothing is uploaded and there is no account.",
                    "Ajoutez une adresse depuis l'inspecteur. Rien n'est envoyé et il n'y a pas de compte.",
                    "أضف عنوانًا من الفاحص. لا شيء يُرفع ولا يوجد حساب."), Mint)
        }

        model.watchlist.toList().forEach { entry ->
            val info: AddressInfo? = infos[entry.address]
            Panel {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text(entry.name.ifBlank { entry.address.take(16) + "..." },
                            style = MaterialTheme.typography.titleSmall, color = Paper)
                        Mono(entry.address.take(28) + if (entry.address.length > 28) "..." else "", 10,
                            MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Text(info?.kind ?: "?", color = Mint, style = MaterialTheme.typography.labelLarge)
                }
                Spacer(Modifier.height(6.dp))
                KeyValue("network", info?.network ?: "unknown")
                KeyValue("spends", info?.spend?.firstOrNull()?.take(60) ?: "not decoded")
                if (model.esploraEnabled) {
                    KeyValue("balance", entry.balanceSats?.let { "${it / 100000000.0} BTC" } ?: "not checked yet")
                    KeyValue("txs", entry.txCount?.toString() ?: "-")
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    TextButton(onClick = { editing = entry; editName = entry.name }) { Text(tr("Rename", "Renommer", "إعادة تسمية")) }
                    TextButton(onClick = { model.remove(entry) }) { Text(tr("Delete", "Supprimer", "حذف"), color = Rose) }
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { exportLauncher.launch("curvelab-watchlist.json") }) { Text(tr("Export", "Exporter", "تصدير")) }
            OutlinedButton(onClick = { importLauncher.launch(arrayOf("application/json", "text/plain")) }) { Text(tr("Import", "Importer", "استيراد")) }
        }

        if (model.esploraEnabled) {
            HonestyCard(
                "Balance checks are not live",
                "They run through the system scheduler, which is roughly every 15 minutes at best and later " +
                    "when the phone is idle or low on battery. Server: " + model.esploraServer + " (third-party, rate-limited).",
                Amber
            )
        } else {
            HonestyCard("Balance lookup is off",
                "Everything above is decoded on the device with the network off. Turning on the optional lookup " +
                    "sends the addresses you watch to a public Esplora server.", Mint)
        }
    }

    editing?.let { e ->
        AlertDialog(
            onDismissRequest = { editing = null },
            title = { Text(tr("Rename", "Renommer", "إعادة تسمية")) },
            text = { OutlinedTextField(value = editName, onValueChange = { editName = it }, singleLine = true) },
            confirmButton = { TextButton(onClick = { model.rename(e, editName); editing = null }) { Text(tr("Save", "Enregistrer", "حفظ")) } },
            dismissButton = { TextButton(onClick = { editing = null }) { Text(tr("Cancel", "Annuler", "إلغاء")) } }
        )
    }
}
