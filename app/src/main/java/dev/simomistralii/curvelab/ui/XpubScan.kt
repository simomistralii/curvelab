package dev.simomistralii.curvelab.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.QrCode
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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * A run of addresses from one extended public key.
 *
 * The BIP-32 screen derived one child at a time, which is not how anyone reads
 * a wallet: you want the first twenty of a chain side by side, and you want
 * them out of the app as a file so they can be checked against something else.
 * An xpub cannot sign, so this stays watch-only by construction, and the screen
 * refuses an xprv the way the core does.
 */
@Composable
fun XpubScanScreen(model: AppModel) {
    var key by remember {
        mutableStateOf("xpub6D4BDPcP2GT577Vvch3R8wDkScZWzQzMMUm3PWbmWvVJrZwQY4VUNgqFJPMM3No2dFDFGTsxxpG5uJh7n7epu4trkrX7x7DogT5Uv6fcLW5")
    }
    var change by remember { mutableIntStateOf(0) }
    var from by remember { mutableStateOf("0") }
    var count by remember { mutableStateOf("20") }
    var busy by remember { mutableStateOf(false) }
    var out by remember { mutableStateOf<JSONObject?>(null) }
    var saved by remember { mutableStateOf<String?>(null) }
    // One row's address shown as a QR code, so a watch-only wallet on another
    // device can take it without anyone retyping it.
    var qr by remember { mutableStateOf<String?>(null) }

    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val clip = LocalClipboardManager.current
    val scroll = rememberScrollState()

    // The two words the picker's answer can leave on screen. They are read here
    // and not inside the callback: that callback is not a composable, so the
    // language has to be resolved while we are still in one.
    val wroteIt = tr("Saved.", "Enregistré.", "حُفظ.")
    val didNot = tr("Could not write the file.", "Impossible d'écrire le fichier.", "تعذّرت كتابة الملف.")

    // The CSV is handed to the system picker rather than written into the app's
    // own folder: the file lands where the person chose it, and the app never
    // asks for storage permission.
    val save = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        val csv = out?.optString("csv").orEmpty()
        if (uri != null && csv.isNotEmpty()) {
            saved = runCatching {
                context.contentResolver.openOutputStream(uri)?.use { it.write(csv.toByteArray()) }
                wroteIt
            }.getOrElse { didNot }
        }
    }

    fun run() {
        busy = true
        saved = null
        scope.launch {
            val raw = withContext(Dispatchers.Default) {
                Core.call(
                    Native.OP_XPUB_SCAN,
                    "key=${key.trim()}|change=$change|from=${from.trim().ifBlank { "0" }}|count=${count.trim().ifBlank { "20" }}"
                )
            }
            out = runCatching { JSONObject(raw) }.getOrNull()
            busy = false
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Text(tr("Address scan", "Balayage d'adresses", "مسح العناوين"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(
            tr("A chain of addresses derived from one xpub, up to ${Native.MAX_SCAN} at a time, with the same rows as a CSV file. Watch-only: an extended public key cannot sign, and an xprv is refused.",
                "Une chaîne d'adresses dérivées d'un xpub, jusqu'à ${Native.MAX_SCAN} à la fois, avec les mêmes lignes en fichier CSV. Lecture seule : une clé publique étendue ne peut pas signer, et un xprv est refusé.",
                "سلسلة عناوين مشتقّة من xpub واحد، حتى ${Native.MAX_SCAN} في المرة، مع نفس الصفوف كملف CSV. للمراقبة فقط: المفتاح العام الممتد لا يوقّع، والـ xprv مرفوض."),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant
        )

        OutlinedTextField(
            value = key, onValueChange = { key = it },
            label = { Text(tr("Extended public key", "Clé publique étendue", "المفتاح العام الممتد")) },
            modifier = Modifier.fillMaxWidth()
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            FilterChip(selected = change == 0, onClick = { change = 0 },
                label = { Text(tr("receive", "réception", "استقبال")) })
            FilterChip(selected = change == 1, onClick = { change = 1 },
                label = { Text(tr("change", "monnaie", "فكّة")) })
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(value = from, onValueChange = { from = it.filter(Char::isDigit) }, singleLine = true,
                label = { Text(tr("from", "depuis", "من")) }, modifier = Modifier.weight(1f))
            OutlinedTextField(value = count, onValueChange = { count = it.filter(Char::isDigit) }, singleLine = true,
                label = { Text(tr("how many", "combien", "كم")) }, modifier = Modifier.weight(1f))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            Button(onClick = { run() }, enabled = !busy) {
                Text(if (busy) tr("Deriving…", "Dérivation…", "جارٍ الاشتقاق…") else tr("Scan", "Balayer", "امسح"))
            }
            val rows = out?.optJSONArray("rows")?.length() ?: 0
            if (rows > 0) {
                OutlinedButton(onClick = {
                    save.launch("curvelab-${out?.optString("network")}-chain$change-$from.csv")
                }) { Text(tr("Save CSV", "Enregistrer le CSV", "احفظ CSV")) }
            }
        }
        saved?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = Mint) }

        out?.takeIf { !it.optBoolean("ok", true) }?.let {
            HonestyCard(tr("Refused", "Refusé", "مرفوض"), it.optString("error"), Rose)
        }

        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            val rows = o.optJSONArray("rows")
            Panel {
                SectionTitle(
                    tr("Chain $change", "Chaîne $change", "السلسلة $change"),
                    "${rows?.length() ?: 0} · ${o.optString("network")}"
                )
                for (i in 0 until (rows?.length() ?: 0)) {
                    val r = rows!!.optJSONObject(i) ?: continue
                    val err = r.optString("error")
                    Column(Modifier.fillMaxWidth().padding(vertical = 6.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Label(r.optString("path"))
                            Spacer(Modifier.weight(1f))
                            if (err.isBlank()) {
                                IconButton(onClick = { qr = r.optString("p2wpkh") }) {
                                    Icon(Icons.Filled.QrCode,
                                        tr("Show QR", "Afficher le QR", "أظهر رمز QR"),
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                                IconButton(onClick = { clip.setText(AnnotatedString(r.optString("p2wpkh"))) }) {
                                    Icon(Icons.Filled.ContentCopy,
                                        tr("Copy", "Copier", "نسخ"),
                                        tint = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            }
                        }
                        if (err.isNotBlank()) {
                            Text(err, style = MaterialTheme.typography.bodySmall, color = Rose)
                        } else {
                            Ltr {
                                Column(Modifier.horizontalScroll(rememberScrollState())) {
                                    Mono(r.optString("p2pkh"), 11)
                                    Mono(r.optString("p2wpkh"), 11, Mint)
                                    Mono(r.optString("p2tr"), 11, Violet)
                                }
                            }
                        }
                    }
                    if (i < (rows?.length() ?: 0) - 1) HorizontalDivider(color = Ink2)
                }
            }
            HonestyCard(
                tr("What the three lines are", "Ce que sont les trois lignes", "ما هي الأسطر الثلاثة"),
                tr("Each index gives one key and three ways of paying it: legacy, segwit v0, and taproot under BIP-86. A wallet shows you whichever one it uses; these are all three of them, derived here from the key you pasted and from nothing else. No network was contacted.",
                    "Chaque index donne une clé et trois façons de la payer : ancienne, segwit v0, et taproot selon BIP-86. Un portefeuille n'affiche que celle qu'il utilise ; voici les trois, dérivées ici de la clé que vous avez collée et de rien d'autre. Aucun réseau n'a été contacté.",
                    "كل فهرس يعطي مفتاحًا واحدًا وثلاث طرق لدفعه: القديمة، وsegwit v0، وتابروت وفق BIP-86. والمحفظة تعرض ما تستعمله هي؛ وهذه الثلاث جميعًا، مشتقّة هنا من المفتاح الذي ألصقته ولا شيء سواه. ولم يُتّصل بأي شبكة."),
                Violet
            )
        }

        qr?.let { value ->
            QrDialog(value, tr("Address", "Adresse", "العنوان")) { qr = null }
        }
    }
}
