package dev.simomistralii.curvelab.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Refresh
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.data.AddressInfo
import dev.simomistralii.curvelab.data.WatchEntry
import dev.simomistralii.curvelab.work.BalanceWorker
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext

@Composable
fun WatchlistScreen(model: AppModel) {
    val context = LocalContext.current
    var editing by remember { mutableStateOf<WatchEntry?>(null) }
    var editName by remember { mutableStateOf("") }
    var serverEdit by remember { mutableStateOf(model.esploraServer) }
    var showLookup by remember { mutableStateOf(false) }
    val scroll = rememberScrollState()

    // Decoding happens off the UI thread. It used to run inside composition,
    // once per address, on the thread drawing the frame.
    var infos by remember { mutableStateOf<Map<String, AddressInfo>>(emptyMap()) }
    LaunchedEffect(model.watchlist.toList()) {
        infos = withContext(Dispatchers.Default) {
            model.watchlist.associate { it.address to model.inspect(it.address) }
        }
    }

    val askNotify = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }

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
        Text(tr("Watchlist", "Liste de suivi", "قائمة المراقبة"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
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
            Panel(accent = if (info?.ok == false) Rose else Mint) {
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    Column(Modifier.weight(1f)) {
                        Text(entry.name.ifBlank { entry.address.take(16) + "..." },
                            style = MaterialTheme.typography.titleSmall, color = Paper)
                        Ltr {
                            Mono(entry.address.take(28) + if (entry.address.length > 28) "..." else "", 10,
                                MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                    Text(info?.kind ?: "?", color = Mint, style = MaterialTheme.typography.labelLarge)
                }
                Spacer(Modifier.height(6.dp))
                KeyValue(tr("network", "réseau", "الشبكة"), info?.network ?: "unknown")
                KeyValue(tr("spends", "dépense", "الإنفاق"), info?.spend?.firstOrNull()?.take(60) ?: "not decoded")
                if (model.esploraEnabled) {
                    KeyValue(tr("balance", "solde", "الرصيد"),
                        entry.balanceSats?.let { "${it / 100000000.0} BTC" }
                            ?: tr("not checked yet", "pas encore vérifié", "لم يُتحقَّق بعد"))
                    KeyValue(tr("txs", "transactions", "المعاملات"), entry.txCount?.toString() ?: "-")
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    TextButton(onClick = { editing = entry; editName = entry.name }) {
                        Text(tr("Rename", "Renommer", "إعادة تسمية"))
                    }
                    TextButton(onClick = { model.remove(entry) }) {
                        Text(tr("Delete", "Supprimer", "حذف"), color = Rose)
                    }
                }
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedButton(onClick = { exportLauncher.launch("curvelab-watchlist.json") }) {
                Text(tr("Export", "Exporter", "تصدير"))
            }
            OutlinedButton(onClick = { importLauncher.launch(arrayOf("application/json", "text/plain")) }) {
                Text(tr("Import", "Importer", "استيراد"))
            }
        }

        // 0.2.0 had the lookup, the server setting and the periodic check in the
        // code with nothing anywhere to turn them on, so the balance rows could
        // never fill in. This is that switch.
        Panel(accent = if (model.esploraEnabled) Amber else Mint) {
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Text(tr("Balance lookup", "Recherche de solde", "جلب الرصيد"),
                        style = MaterialTheme.typography.titleSmall, color = Paper)
                    Label(
                        if (model.esploraEnabled)
                            tr("On: the addresses you watch are sent to the server below.",
                                "Activée : les adresses suivies sont envoyées au serveur ci-dessous.",
                                "مفعّلة: تُرسل العناوين المتابَعة إلى الخادم أدناه.")
                        else
                            tr("Off: everything above is decoded on the device, network or not.",
                                "Désactivée : tout ci-dessus est décodé sur l'appareil, réseau ou pas.",
                                "معطّلة: كل ما سبق يُفكّ على الجهاز، بشبكة أو بدونها.")
                    )
                }
                Switch(checked = model.esploraEnabled, onCheckedChange = { on ->
                    model.toggleEsplora(on)
                    if (on) {
                        if (Build.VERSION.SDK_INT >= 33) askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
                        BalanceWorker.schedule(context)
                        showLookup = true
                    } else {
                        BalanceWorker.cancel(context)
                    }
                })
            }
            AnimatedVisibility(visible = model.esploraEnabled || showLookup) {
                Column {
                    Spacer(Modifier.height(10.dp))
                    OutlinedTextField(
                        value = serverEdit,
                        onValueChange = { serverEdit = it },
                        singleLine = true,
                        label = { Text(tr("Esplora server", "Serveur Esplora", "خادم Esplora")) },
                        trailingIcon = {
                            IconButton(onClick = { model.chooseServer(serverEdit.trim()) }) {
                                Icon(Icons.Filled.Refresh, tr("Save", "Enregistrer", "حفظ"))
                            }
                        },
                        modifier = Modifier.fillMaxWidth()
                    )
                    Label(tr("Your own node works here: a public server is only the default.",
                        "Votre propre nœud fonctionne ici : un serveur public n'est que le réglage par défaut.",
                        "يعمل هنا خادمك الخاص: والخادم العام مجرد إعداد افتراضي."))
                    Spacer(Modifier.height(8.dp))
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Switch(checked = model.allowCleartext,
                            onCheckedChange = { model.toggleCleartext(it) })
                        Spacer(Modifier.width(10.dp))
                        Column {
                            Text(tr("Allow http to my own node", "Autoriser http vers mon nœud", "اسمح بـ http إلى عقدتي"),
                                style = MaterialTheme.typography.bodyMedium, color = Paper)
                            Label(tr("A node on your home network usually has no certificate. Off, only https is used.",
                                "Un nœud sur votre réseau local n'a généralement pas de certificat. Désactivé, seul https est utilisé.",
                                "عقدة في شبكتك المنزلية عادةً بلا شهادة. وعند الإيقاف، يُستعمل https وحده."))
                        }
                    }
                }
            }
        }

        if (model.esploraEnabled) {
            HonestyCard(
                tr("Balance checks are not live", "Les soldes ne sont pas en direct", "الأرصدة ليست مباشرة"),
                tr("They run through the system scheduler, which is roughly every 15 minutes at best and later " +
                        "when the phone is idle or low on battery. Server: ${model.esploraServer}",
                    "Elles passent par le planificateur du système : environ toutes les 15 minutes au mieux, et " +
                        "plus tard si le téléphone est inactif ou à court de batterie. Serveur : ${model.esploraServer}",
                    "تمرّ عبر مجدول النظام: كل 15 دقيقة تقريبًا في أحسن الأحوال، وأبعد إذا كان الهاتف خاملًا أو " +
                        "بطاريته منخفضة. الخادم: ${model.esploraServer}"),
                Amber
            )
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
