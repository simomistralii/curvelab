package dev.simomistralii.curvelab.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Adjust
import androidx.compose.material.icons.filled.Code
import androidx.compose.material.icons.filled.ContentCopy
import androidx.compose.material.icons.filled.Draw
import androidx.compose.material.icons.filled.Park
import androidx.compose.material.icons.filled.Tag
import androidx.compose.material.icons.filled.Translate
import androidx.compose.material.icons.filled.Share
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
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
 * The small tools: one input, one answer from the core, nothing hidden.
 *
 * Each of these existed inside the core and had no way in from the app. They
 * are deliberately plain: a lab tool is useful when you can see exactly what it
 * was given and exactly what came back.
 */

/** Runs an op off the UI thread and hands back the parsed answer. */
@Composable
private fun rememberRunner(): Pair<JSONObject?, (Int, String) -> Unit> {
    var out by remember { mutableStateOf<JSONObject?>(null) }
    val scope = rememberCoroutineScope()
    val run: (Int, String) -> Unit = { op, input ->
        scope.launch {
            val raw = withContext(Dispatchers.Default) { Core.call(op, input) }
            out = runCatching { JSONObject(raw) }.getOrNull()
        }
    }
    return out to run
}

@Composable
private fun CopyRow(label: String, value: String) {
    val clip = LocalClipboardManager.current
    Row(Modifier.fillMaxWidth().padding(vertical = 3.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Label(label)
            Ltr { Mono(value, 11) }
        }
        IconButton(onClick = { clip.setText(AnnotatedString(value)) }) {
            Icon(Icons.Filled.ContentCopy, tr("Copy", "Copier", "نسخ"),
                tint = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/**
 * Hands one result to whatever the person picks in the system chooser.
 *
 * A result could be copied one value at a time and not sent anywhere as a
 * whole, so checking a figure against someone else meant retyping it. The text
 * carries what the tool was given as well as what it answered, because a
 * digest with no input beside it cannot be checked by the person reading it.
 */
@Composable
private fun ShareRow(subject: String, body: String) {
    val context = LocalContext.current
    val label = tr("Share this result", "Partager ce résultat", "شارك هذه النتيجة")
    TextButton(onClick = {
        val send = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(android.content.Intent.EXTRA_SUBJECT, subject)
            putExtra(android.content.Intent.EXTRA_TEXT, body)
        }
        runCatching { context.startActivity(android.content.Intent.createChooser(send, subject)) }
    }) {
        Icon(Icons.Filled.Share, null, tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.width(6.dp))
        Text(label)
    }
}

/** A mark, the name, one line of why, then the body. Every tool is this shape. */
@Composable
private fun ToolFrame(
    icon: ImageVector,
    title: String,
    subtitle: String,
    accent: Color = Mint,
    content: @Composable ColumnScope.() -> Unit,
) {
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        ScreenHeader(icon, title, subtitle, accent)
        content()
    }
}

@Composable
private fun Problem(o: JSONObject?) {
    val err = o?.takeIf { !it.optBoolean("ok", true) }?.optString("error").orEmpty()
    AnimatedVisibility(visible = err.isNotBlank()) {
        HonestyCard(tr("Refused", "Refusé", "مرفوض"), err, Rose)
    }
}

// ---------------------------------------------------------------------------
// Hashes
// ---------------------------------------------------------------------------

@Composable
fun HashScreen(model: AppModel) {
    var data by remember { mutableStateOf("abc") }
    var asText by remember { mutableStateOf(true) }
    var key by remember { mutableStateOf("") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Tag,
        tr("Hashes", "Empreintes", "البصمات"),
        tr("The digests Bitcoin is built on, over the bytes you give. The same code the Selftest screen checks against FIPS 180-4 and RFC 4231.",
            "Les empreintes sur lesquelles Bitcoin repose, sur les octets que vous donnez. Le même code que l'autotest vérifie face à FIPS 180-4 et RFC 4231.",
            "البصمات التي بُني عليها بيتكوين، على البايتات التي تعطيها. نفس الشيفرة التي يتحقّق منها الاختبار الذاتي أمام FIPS 180-4 وRFC 4231.")
    ) {
        OutlinedTextField(value = data, onValueChange = { data = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Input", "Entrée", "المدخل")) }, modifier = Modifier.fillMaxWidth())
        ChipRow {
            FilterChip(selected = asText, onClick = { asText = true }, colors = labChipColors(),
                label = { Text(tr("text", "texte", "نص")) })
            FilterChip(selected = !asText, onClick = { asText = false }, colors = labChipColors(),
                label = { Text("hex") })
        }
        OutlinedTextField(value = key, onValueChange = { key = it }, textStyle = ltrFieldStyle(), singleLine = true,
            label = { Text(tr("HMAC key, hex, optional", "Clé HMAC, hex, facultative", "مفتاح HMAC، ست عشري، اختياري")) },
            modifier = Modifier.fillMaxWidth())
        Button(onClick = {
            val k = if (key.isBlank()) "" else "|key=${key.trim()}"
            run(Native.OP_HASH, "data=${data.trim()}|enc=${if (asText) "text" else "hex"}$k")
        }) { Text(tr("Hash it", "Calculer", "احسب")) }

        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            Panel {
                SectionTitle(tr("Digests", "Empreintes", "البصمات"), "${o.optInt("bytes")} bytes")
                CopyRow("SHA-256", o.optString("sha256"))
                CopyRow("SHA-256d", o.optString("sha256d"))
                CopyRow("SHA-512", o.optString("sha512"))
                CopyRow("RIPEMD-160", o.optString("ripemd160"))
                CopyRow("HASH160", o.optString("hash160"))
                if (o.has("hmac_sha256")) {
                    CopyRow("HMAC-SHA256", o.optString("hmac_sha256"))
                    CopyRow("HMAC-SHA512", o.optString("hmac_sha512"))
                }
                ShareRow("Curve Lab · hashes", buildString {
                    append("input (").append(o.optString("enc")).append(", ")
                        .append(o.optInt("bytes")).append(" bytes): ").append(data.trim()).append('\n')
                    append("sha256: ").append(o.optString("sha256")).append('\n')
                    append("sha256d: ").append(o.optString("sha256d")).append('\n')
                    append("ripemd160: ").append(o.optString("ripemd160")).append('\n')
                    append("hash160: ").append(o.optString("hash160")).append('\n')
                    append("sha512: ").append(o.optString("sha512")).append('\n')
                    if (o.has("hmac_sha256")) {
                        append("hmac_sha256: ").append(o.optString("hmac_sha256")).append('\n')
                        append("hmac_sha512: ").append(o.optString("hmac_sha512")).append('\n')
                    }
                    append("Computed on this device by Curve Lab.")
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Base58 and Bech32
// ---------------------------------------------------------------------------

@Composable
fun CodecScreen(model: AppModel) {
    var decoding by remember { mutableStateOf(true) }
    var kind by remember { mutableStateOf("base58check") }
    var data by remember { mutableStateOf("1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH") }
    var version by remember { mutableStateOf("0") }
    var hrp by remember { mutableStateOf("bc") }
    var witver by remember { mutableStateOf("0") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Translate,
        tr("Codecs", "Codages", "الترميزات"),
        tr("Base58Check, Bech32 and Bech32m in both directions, with the checksum shown and a refusal worded the way the BIP words it.",
            "Base58Check, Bech32 et Bech32m dans les deux sens, avec la somme de contrôle affichée et un refus formulé comme le BIP le formule.",
            "Base58Check وBech32 وBech32m في الاتجاهين، مع إظهار المجموع التحققي ورفض بصياغة الـ BIP نفسها.")
    ) {
        ChipRow {
            FilterChip(selected = decoding, onClick = { decoding = true }, colors = labChipColors(),
                label = { Text(tr("Decode", "Décoder", "فك")) })
            FilterChip(selected = !decoding, onClick = { decoding = false }, colors = labChipColors(),
                label = { Text(tr("Encode", "Encoder", "ترميز")) })
        }
        ChipRow {
            listOf("base58check", "bech32", "bech32m", "base58").forEach { k ->
                FilterChip(selected = kind == k, onClick = { kind = k }, colors = labChipColors(),
                    label = { Text(k) })
            }
        }
        OutlinedTextField(value = data, onValueChange = { data = it }, textStyle = ltrFieldStyle(),
            label = { Text(if (decoding) tr("String", "Chaîne", "النص") else tr("Payload, hex", "Charge utile, hex", "الحمولة، ست عشري")) },
            modifier = Modifier.fillMaxWidth())
        if (!decoding) {
            if (kind == "base58check") {
                OutlinedTextField(value = version, onValueChange = { version = it }, singleLine = true,
                    label = { Text(tr("Version byte", "Octet de version", "بايت الإصدار")) })
            } else if (kind != "base58") {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = hrp, onValueChange = { hrp = it }, singleLine = true,
                        label = { Text("hrp") }, modifier = Modifier.weight(1f))
                    OutlinedTextField(value = witver, onValueChange = { witver = it }, singleLine = true,
                        label = { Text(tr("witness version", "version témoin", "إصدار الشاهد")) },
                        modifier = Modifier.weight(1f))
                }
            }
        }
        Button(onClick = {
            val extra = when {
                decoding -> ""
                kind == "base58check" -> "|version=${version.trim()}"
                kind == "base58" -> ""
                else -> "|hrp=${hrp.trim()}|witver=${witver.trim()}"
            }
            run(Native.OP_CODEC, "op=${if (decoding) "decode" else "encode"}|kind=$kind|data=${data.trim()}$extra")
        }) { Text(tr("Run", "Exécuter", "نفّذ")) }

        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            Panel {
                SectionTitle(tr("Result", "Résultat", "النتيجة"),
                    if (o.optBoolean("checksum")) tr("checksum ok", "somme vérifiée", "المجموع صحيح") else "")
                CopyRow(tr("output", "sortie", "الناتج"), o.optString("result"))
                if (o.has("version")) KeyValue(tr("version", "version", "الإصدار"), o.optInt("version").toString())
                if (o.has("hrp")) KeyValue("hrp", o.optString("hrp"))
                if (o.has("witver")) KeyValue(tr("witness version", "version témoin", "إصدار الشاهد"), o.optInt("witver").toString())
                if (o.has("encoding")) KeyValue(tr("encoding", "encodage", "الترميز"), o.optString("encoding"))
                if (o.has("bytes")) KeyValue(tr("bytes", "octets", "البايتات"), o.optInt("bytes").toString())
            }
        }
    }
}

// ---------------------------------------------------------------------------
// SEC1 points
// ---------------------------------------------------------------------------

@Composable
fun PointScreen(model: AppModel) {
    var key by remember { mutableStateOf("0279be667ef9dcbbac55a06295ce870b07029bfcdb2dce28d959f2815b16f81798") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Adjust,
        tr("Public keys", "Clés publiques", "المفاتيح العامة"),
        tr("Paste a SEC1 point, compressed or not. It is decompressed, checked against y² = x³ + 7, and shown both ways. A point that is not on the curve is refused with the reason.",
            "Collez un point SEC1, compressé ou non. Il est décompressé, vérifié face à y² = x³ + 7, et montré dans les deux formes. Un point hors de la courbe est refusé avec la raison.",
            "ألصق نقطة SEC1، مضغوطة أو لا. تُفكّ وتُتحقَّق أمام y² = x³ + 7 وتُعرض بالشكلين. والنقطة خارج المنحنى تُرفض مع السبب.")
    ) {
        OutlinedTextField(value = key, onValueChange = { key = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Point, hex", "Point, hex", "النقطة، ست عشري")) }, modifier = Modifier.fillMaxWidth())
        Button(onClick = { run(Native.OP_SEC1, "key=${key.trim()}") }) {
            Text(tr("Decode", "Décoder", "فك"))
        }
        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            Panel {
                SectionTitle(tr("On the curve", "Sur la courbe", "على المنحنى"),
                    if (o.optInt("parity") == 0) "y even" else "y odd")
                CopyRow("x", o.optString("x"))
                CopyRow("y", o.optString("y"))
                CopyRow(tr("compressed", "compressé", "مضغوط"), o.optString("compressed"))
                CopyRow(tr("uncompressed", "non compressé", "غير مضغوط"), o.optString("uncompressed"))
                ShareRow("Curve Lab · public key", buildString {
                    append("x: ").append(o.optString("x")).append('\n')
                    append("y: ").append(o.optString("y")).append('\n')
                    append("compressed: ").append(o.optString("compressed")).append('\n')
                    append("uncompressed: ").append(o.optString("uncompressed")).append('\n')
                    append("on secp256k1: ").append(o.optBoolean("on_curve"))
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Schnorr, BIP-340
// ---------------------------------------------------------------------------

@Composable
fun SchnorrScreen(model: AppModel) {
    var msg by remember { mutableStateOf("243F6A8885A308D313198A2E03707344A4093822299F31D0082EFA98EC4E6C89") }
    var pk by remember { mutableStateOf("DFF1D77F2A671C5F36183726DB2341BE58FEAE1DA2DECED843240F7B502BA659") }
    var sig by remember { mutableStateOf("6896BD60EEAE296DB48A229FF71DFE071BDE413E6D43F917DC8DCF8C78DE33418906D11AC976ABCCB20B091292BFF4EA897EFCB639EA871CFA95F6DE339E4B0A") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Draw,
        tr("Schnorr signatures", "Signatures Schnorr", "تواقيع شنور"),
        tr("BIP-340 verification: x-only key, 64-byte signature, 32-byte message. The app verifies; it does not sign for you and has no key import.",
            "Vérification BIP-340 : clé x seule, signature de 64 octets, message de 32 octets. L'appli vérifie ; elle ne signe pas à votre place et n'importe aucune clé.",
            "تحقّق BIP-340: مفتاح x فقط، توقيع 64 بايت، رسالة 32 بايت. التطبيق يتحقّق؛ ولا يوقّع عنك ولا يستورد مفاتيح.")
    ) {
        OutlinedTextField(value = msg, onValueChange = { msg = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Message, 32 bytes hex", "Message, 32 octets hex", "الرسالة، 32 بايت")) },
            modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = pk, onValueChange = { pk = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Public key, x-only", "Clé publique, x seul", "المفتاح العام، x فقط")) },
            modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = sig, onValueChange = { sig = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Signature, 64 bytes", "Signature, 64 octets", "التوقيع، 64 بايت")) },
            modifier = Modifier.fillMaxWidth())
        Button(onClick = {
            run(Native.OP_SCHNORR_VERIFY, "msg=${msg.trim()}|pk=${pk.trim()}|sig=${sig.trim()}")
        }) { Text(tr("Verify", "Vérifier", "تحقّق")) }

        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            val valid = o.optBoolean("valid")
            Panel(accent = if (valid) Mint else Rose) {
                SectionTitle(
                    if (valid) tr("Verifies", "Vérifiée", "صحيح")
                    else tr("Does not verify", "Non vérifiée", "غير صحيح")
                )
                if (!valid) Text(o.optString("reason"), style = MaterialTheme.typography.bodySmall, color = Rose)
                CopyRow(tr("key", "clé", "المفتاح"), o.optString("pk"))
            }
            HonestyCard(
                tr("What a pass means", "Ce qu'une vérification signifie", "ماذا يعني النجاح"),
                tr("It means this signature matches this key and this message under BIP-340. It says nothing about where the key came from or what it controls.",
                    "Cela veut dire que cette signature correspond à cette clé et à ce message selon BIP-340. Cela ne dit rien de l'origine de la clé ni de ce qu'elle contrôle.",
                    "يعني أن هذا التوقيع يطابق هذا المفتاح وهذه الرسالة وفق BIP-340. ولا يقول شيئًا عن مصدر المفتاح ولا عمّا يتحكّم فيه.")
            )
        }
    }
}

// ---------------------------------------------------------------------------
// Taproot tweak
// ---------------------------------------------------------------------------

@Composable
fun TaprootScreen(model: AppModel) {
    var key by remember { mutableStateOf("cc8a4bc64d897bddc5fbc2f670f7a8ba0b386779106cf1223c6fc5d7cd6fc115") }
    var merkle by remember { mutableStateOf("") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Park,
        tr("Taproot tweak", "Ajustement taproot", "تعديل تابروت"),
        tr("Internal key, tweak, output key, address: the three steps BIP-341 puts between a key and a bc1p address. With no merkle root this is BIP-86, which is what a wallet derives.",
            "Clé interne, ajustement, clé de sortie, adresse : les trois étapes que BIP-341 place entre une clé et une adresse bc1p. Sans racine de Merkle, c'est BIP-86, ce que dérive un portefeuille.",
            "المفتاح الداخلي، التعديل، مفتاح الخرج، العنوان: الخطوات الثلاث التي يضعها BIP-341 بين المفتاح وعنوان bc1p. وبلا جذر ميركل يكون BIP-86، وهو ما تشتقّه المحفظة.")
    ) {
        OutlinedTextField(value = key, onValueChange = { key = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("Internal key", "Clé interne", "المفتاح الداخلي")) }, modifier = Modifier.fillMaxWidth())
        OutlinedTextField(value = merkle, onValueChange = { merkle = it }, textStyle = ltrFieldStyle(), singleLine = true,
            label = { Text(tr("Merkle root, optional", "Racine de Merkle, facultative", "جذر ميركل، اختياري")) },
            modifier = Modifier.fillMaxWidth())
        Button(onClick = {
            val m = if (merkle.isBlank()) "" else "|merkle=${merkle.trim()}"
            run(Native.OP_TAPROOT, "key=${key.trim()}$m")
        }) { Text(tr("Tweak", "Ajuster", "عدّل")) }

        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            Panel(accent = Violet) {
                SectionTitle(tr("Three steps", "Trois étapes", "ثلاث خطوات"),
                    if (o.optInt("parity") == 0) "even" else "odd")
                CopyRow(tr("1. internal key", "1. clé interne", "1. المفتاح الداخلي"), o.optString("internal"))
                CopyRow(tr("2. tweak", "2. ajustement", "2. التعديل"), o.optString("tweak"))
                CopyRow(tr("3. output key", "3. clé de sortie", "3. مفتاح الخرج"), o.optString("output"))
                CopyRow(tr("address", "adresse", "العنوان"), o.optString("address"))
                CopyRow("scriptPubKey", o.optString("script"))
                ShareRow("Curve Lab · taproot tweak", buildString {
                    append("internal key: ").append(o.optString("internal")).append('\n')
                    append("tweak: ").append(o.optString("tweak")).append('\n')
                    append("output key: ").append(o.optString("output")).append('\n')
                    append("address: ").append(o.optString("address")).append('\n')
                    append("scriptPubKey: ").append(o.optString("script")).append('\n')
                    append("merkle root: ").append(merkle.trim().ifBlank { "none, so this is BIP-86" })
                })
            }
        }
    }
}

// ---------------------------------------------------------------------------
// scriptPubKey
// ---------------------------------------------------------------------------

@Composable
fun ScriptScreen(model: AppModel) {
    var script by remember { mutableStateOf("0014751e76e8199196d454941c45d1b3a323f1433bd6") }
    val (out, run) = rememberRunner()

    ToolFrame(
        Icons.Filled.Code,
        tr("Script decoder", "Décodeur de script", "مفكّك السكربت"),
        tr("A scriptPubKey in, its opcodes and type out. It reads the script; it never runs one.",
            "Un scriptPubKey en entrée, ses opcodes et son type en sortie. Il lit le script ; il n'en exécute jamais.",
            "سكربت الخرج يدخل، وتخرج أوامره ونوعه. يقرأ السكربت ولا ينفّذه أبدًا.")
    ) {
        OutlinedTextField(value = script, onValueChange = { script = it }, textStyle = ltrFieldStyle(),
            label = { Text(tr("scriptPubKey, hex", "scriptPubKey, hex", "scriptPubKey، ست عشري")) },
            modifier = Modifier.fillMaxWidth())
        Button(onClick = { run(Native.OP_SCRIPT, "script=${script.trim()}") }) {
            Text(tr("Decode", "Décoder", "فك"))
        }
        Problem(out)
        out?.takeIf { it.optBoolean("ok") }?.let { o ->
            Panel {
                SectionTitle(o.optString("type").uppercase(), "${o.optInt("ops")} ops · ${o.optInt("bytes")} bytes")
                Ltr { Mono(o.optString("asm"), 11) }
                Spacer(Modifier.height(8.dp))
                val addr = o.optString("address")
                if (addr.isNotBlank() && addr != "null") CopyRow(tr("address", "adresse", "العنوان"), addr)
                ShareRow("Curve Lab · script", buildString {
                    append("scriptPubKey: ").append(script.trim()).append('\n')
                    append("type: ").append(o.optString("type")).append('\n')
                    append("asm: ").append(o.optString("asm")).append('\n')
                    if (addr.isNotBlank() && addr != "null") append("address: ").append(addr)
                })
            }
        }
    }
}
