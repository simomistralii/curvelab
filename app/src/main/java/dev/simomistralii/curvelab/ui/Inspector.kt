package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.data.AddressInfo

@Composable
fun InspectorScreen(model: AppModel, initialAddress: String = "") {
    var text by remember { mutableStateOf(initialAddress) }
    var result by remember { mutableStateOf(if (initialAddress.isBlank()) null else model.inspect(initialAddress)) }
    var name by remember { mutableStateOf("") }
    var scanning by remember { mutableStateOf(false) }
    // The address shown as a QR code, so one that came in off a screen can go
    // back out to another device without being retyped.
    var qr by remember { mutableStateOf<String?>(null) }
    val clip = androidx.compose.ui.platform.LocalClipboardManager.current
    val scroll = rememberScrollState()

    if (scanning) {
        ScanScreen(
            onResult = { scanned -> text = scanned; result = model.inspect(scanned); scanning = false },
            onClose = { scanning = false }
        )
        return
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text(tr("Address inspector", "Inspecteur d'adresses", "فاحص العناوين"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("Decoded locally. Nothing leaves the phone.",
                "Décodé sur l'appareil. Rien ne quitte le téléphone.",
                "يُفكّ الترميز على الجهاز. لا شيء يغادر هاتفك."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            label = { Text(tr("Bitcoin address", "Adresse Bitcoin", "عنوان بيتكوين")) },
            singleLine = true,
            textStyle = androidx.compose.ui.text.TextStyle(
                textDirection = androidx.compose.ui.text.style.TextDirection.Ltr
            ),
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp)
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { result = model.inspect(text) }, enabled = text.isNotBlank()) {
                Text(tr("Inspect", "Inspecter", "افحص"))
            }
            OutlinedButton(onClick = { scanning = true }) {
                Text(tr("Scan", "Scanner", "امسح"))
            }
            OutlinedButton(onClick = { text = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4" }) {
                Text(tr("Example", "Exemple", "مثال"))
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            // Pasting was the one way in that the screen did not offer: an
            // address usually arrives in a message, not on a camera.
            TextButton(onClick = {
                val pasted = clip.getText()?.text?.trim().orEmpty()
                if (pasted.isNotBlank()) { text = pasted; result = model.inspect(pasted) }
            }) { Text(tr("Paste", "Coller", "لصق")) }
            TextButton(onClick = { qr = text.trim() }, enabled = result?.ok == true) {
                Text(tr("Show QR", "Afficher le QR", "أظهر رمز QR"))
            }
        }

        qr?.let { value ->
            QrDialog(value, tr("Address", "Adresse", "العنوان")) { qr = null }
        }

        result?.let { info ->
            if (!info.ok) {
                HonestyCard(tr("Not a valid address", "Adresse invalide", "عنوان غير صالح"),
                    info.error ?: tr("unknown error", "erreur inconnue", "خطأ غير معروف"), Rose)
            } else {
                Panel {
                    SectionTitle("${info.kind} / ${info.network}")
                    KeyValue(tr("type", "type", "النوع"), info.kind)
                    KeyValue(tr("network", "réseau", "الشبكة"), info.network)
                    KeyValue(tr("payload", "charge utile", "الحمولة"),
                        info.payload.take(24) + if (info.payload.length > 24) "..." else "")
                    Spacer(Modifier.height(8.dp))
                    Label(tr("scriptPubKey", "scriptPubKey", "scriptPubKey"))
                    Ltr { Mono(info.script) }
                }
                Panel {
                    SectionTitle(tr("What can spend it", "Ce qui peut le dépenser", "ما يمكنه إنفاقه"))
                    val lang = LocalLang.current
                    spendFor(info.kind, lang).forEach { s ->
                        Row(Modifier.padding(vertical = 3.dp)) {
                            Text("•  ", color = Mint)
                            Text(s, style = MaterialTheme.typography.bodySmall, color = Paper)
                        }
                    }
                    Label(noteFor(info.kind, lang))
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = name, onValueChange = { name = it },
                        label = { Text(tr("Name it (optional)", "Nom (facultatif)", "اسم اختياري")) },
                        singleLine = true,
                        modifier = Modifier.weight(1f), shape = RoundedCornerShape(14.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { model.addToWatchlist(info, name); name = "" }) {
                        Text(tr("Watch", "Suivre", "راقب"))
                    }
                }
            }
        }

        result?.takeIf { it.ok }?.let { info -> QuantumPanel(info) }

        HonestyCard(
            tr("Both routes work offline", "Les deux chemins marchent hors ligne", "الطريقان يعملان دون شبكة"),
            tr("Pasting and scanning both decode on the device, so the inspector works with the network off. " +
                    "The scanner uses an embedded decoder, not Google Play Services.",
                "Le collage et le scan décodent tous deux sur l'appareil, donc l'inspecteur marche sans réseau. " +
                    "Le scanner utilise un décodeur embarqué, pas les services Google Play.",
                "اللصق والمسح كلاهما يفكّ الترميز على الجهاز، لذا يعمل الفاحص دون شبكة. " +
                    "ويستعمل الماسح قارئًا مدمجًا لا خدمات Google Play.")
        )
    }
}

@Composable
private fun QuantumPanel(info: AddressInfo) {
    val keyBased = info.kind == "P2PKH" || info.kind == "P2WPKH" || info.kind == "P2TR"
    Panel(accent = Violet) {
        SectionTitle(tr("Under a quantum adversary", "Face à un adversaire quantique", "في مواجهة خصم كمومي"))
        Text(
            if (keyBased)
                tr("This address commits to a public key. Once that key is on chain, an adversary with a " +
                        "large enough fault-tolerant quantum computer could run Shor's algorithm against it " +
                        "and derive the private key. Until the key is revealed, the hash is the only thing " +
                        "standing in the way.",
                    "Cette adresse engage une clé publique. Une fois la clé publiée sur la chaîne, un adversaire " +
                        "disposant d'un ordinateur quantique tolérant aux fautes assez grand pourrait lui appliquer " +
                        "l'algorithme de Shor et retrouver la clé privée. Tant que la clé n'est pas révélée, seul le " +
                        "hachage fait obstacle.",
                    "هذا العنوان يلتزم بمفتاح عام. وبعد ظهور المفتاح على السلسلة، يستطيع خصم يملك حاسوبًا كموميًا " +
                        "متحمّلًا للأخطاء أن يطبّق عليه خوارزمية شور ويستخرج المفتاح الخاص. وإلى أن يُكشف المفتاح، " +
                        "فالتجزئة هي الحائل الوحيد.")
            else
                tr("This address commits to a script hash, not a key. What a quantum adversary could do " +
                        "depends entirely on the script, which the address does not reveal; this app will not " +
                        "guess at it.",
                    "Cette adresse engage un hachage de script, pas une clé. Ce qu'un adversaire quantique " +
                        "pourrait faire dépend entièrement du script, que l'adresse ne révèle pas ; cette " +
                        "application ne le devinera pas.",
                    "هذا العنوان يلتزم بتجزئة نص برمجي، لا بمفتاح. وما يستطيعه الخصم الكمومي يعتمد كليًا على " +
                        "النص البرمجي الذي لا يكشفه العنوان؛ وهذا التطبيق لا يخمّنه."),
            style = MaterialTheme.typography.bodySmall, color = Paper
        )
        Spacer(Modifier.height(10.dp))
        Label(tr("What the proposed output type changes",
            "Ce que changerait le type de sortie proposé",
            "ما يغيّره نوع المخرجات المقترح"))
        Text(
            tr("Note 000011 of Anthropic's crypto-notes examines a design by Antoine Poinsot and nine " +
                    "collaborators: an output that is a Merkle root over leaves, with an everyday ECC leaf " +
                    "and a permanent post-quantum leaf using SHRINCS, a hash-based scheme built on SHA-256. " +
                    "A later soft fork could then disable the ECC leaves without confiscating anything, " +
                    "because every owner keeps the backup leaf. A stateless SHRINCS signature costs 5,777 " +
                    "bytes, which is why the same note puts a block at roughly 300 payments through backups " +
                    "against 4,700 Taproot payments today.",
                "La note 000011 des crypto-notes d'Anthropic examine un projet d'Antoine Poinsot et de neuf " +
                    "collaborateurs : une sortie qui est une racine de Merkle sur des feuilles, avec une feuille " +
                    "ECC ordinaire et une feuille post-quantique permanente fondée sur SHRINCS, schéma à base de " +
                    "hachage construit sur SHA-256. Un soft fork ultérieur pourrait alors désactiver les feuilles " +
                    "ECC sans rien confisquer, chacun gardant la feuille de secours. Une signature SHRINCS sans " +
                    "état coûte 5 777 octets, d'où l'estimation de la même note : environ 300 paiements par bloc " +
                    "via les secours, contre 4 700 paiements Taproot aujourd'hui.",
                "تتناول الملاحظة 000011 من ملاحظات أنثروبيك البحثية تصميمًا لأنطوان بوانسو وتسعة معه: مخرجات " +
                    "تكون جذر ميركل على أوراق، بورقة ECC للاستعمال اليومي وورقة كمومية دائمة تعتمد على SHRINCS، " +
                    "وهو مخطط قائم على التجزئة مبناه SHA-256. ويمكن لاحقًا لتفريع لين أن يعطّل أوراق ECC دون " +
                    "مصادرة، لأن كل مالك يحتفظ بورقة الاحتياط. توقيع SHRINCS بلا حالة يكلّف 5777 بايت، ولهذا " +
                    "تقدّر الملاحظة نفسها نحو 300 دفعة في الكتلة عبر الاحتياط مقابل 4700 دفعة Taproot اليوم."),
            style = MaterialTheme.typography.bodySmall, color = Paper
        )
        Spacer(Modifier.height(10.dp))
        Label(tr("Assumptions, stated rather than hidden",
            "Hypothèses, énoncées plutôt que cachées",
            "الافتراضات معلنة لا مخفية"))
        Text(
            tr("1. That a cryptographically relevant quantum computer exists. None is known to. " +
                    "2. That the design above is a proposal, not consensus; nothing on chain uses it yet. " +
                    "3. That the numbers quoted are the note's, not measurements of ours. " +
                    "This app gives no timeline and no confidence figure, because it cannot support one.",
                "1. Qu'un ordinateur quantique pertinent pour la cryptographie existe. Aucun n'est connu. " +
                    "2. Que le projet ci-dessus est une proposition, pas un consensus ; rien sur la chaîne ne " +
                    "l'utilise. 3. Que les chiffres cités sont ceux de la note, pas nos mesures. " +
                    "Cette application ne donne ni échéance ni indice de confiance, faute de pouvoir les étayer.",
                "1. أن يوجد حاسوب كمومي ذو جدوى تشفيرية. ولا يُعرف وجوده. " +
                    "2. أن التصميم المذكور اقتراح لا إجماع؛ ولا شيء على السلسلة يستعمله بعد. " +
                    "3. أن الأرقام المذكورة هي أرقام الملاحظة لا قياساتنا. " +
                    "ولا يعطي هذا التطبيق موعدًا ولا نسبة ثقة، لأنه لا يستطيع إسنادها."),
            style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f)
        )
        Spacer(Modifier.height(6.dp))
        Ltr {
            Mono("source: crypto-notes note 000011 (github.com/anthropics/crypto-notes)", 10,
                MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}


/** The core returns English descriptions; the screen localises them by type. */
@Composable
private fun spendFor(kind: String, lang: Lang): List<String> = when (kind) {
    "P2PKH" -> listOf(
        tr("Spendable with an ECDSA signature plus the full public key, hashed to this 20-byte digest.",
            "Dépensable avec une signature ECDSA et la clé publique complète, hachée vers ces 20 octets.",
            "قابل للإنفاق بتوقيع ECDSA مع المفتاح العام الكامل، مجزَّأً إلى هذه العشرين بايت."),
        tr("The public key is revealed on the first spend from this address.",
            "La clé publique est révélée au premier dépense depuis cette adresse.",
            "يُكشف المفتاح العام عند أول إنفاق من هذا العنوان.")
    )
    "P2WPKH" -> listOf(
        tr("Spendable with an ECDSA signature from the private key behind the 20-byte key hash.",
            "Dépensable avec une signature ECDSA de la clé privée derrière ce hachage de 20 octets.",
            "قابل للإنفاق بتوقيع ECDSA من المفتاح الخاص خلف تجزئة العشرين بايت."),
        tr("The public key is revealed in the witness of the first spend.",
            "La clé publique est révélée dans le témoin du premier dépense.",
            "يُكشف المفتاح العام في الشاهد عند أول إنفاق.")
    )
    "P2SH" -> listOf(
        tr("Spendable by a redeem script whose HASH160 equals this 20-byte digest.",
            "Dépensable par un script de rachat dont le HASH160 égale ces 20 octets.",
            "قابل للإنفاق بنص برمجي استردادي يساوي HASH160 الخاص به هذه العشرين بايت."),
        tr("The redeem script stays hidden until the first spend.",
            "Le script de rachat reste caché jusqu'au premier dépense.",
            "يبقى النص الاستردادي مخفيًا حتى أول إنفاق.")
    )
    "P2WSH" -> listOf(
        tr("Spendable by whatever witness script hashes to this 32-byte SHA-256 digest.",
            "Dépensable par le script témoin dont le hachage SHA-256 égale ces 32 octets.",
            "قابل للإنفاق بأي نص شاهد تساوي تجزئته SHA-256 هذه الاثنتين والثلاثين بايت."),
        tr("The address alone does not say what that script is; only the spender knows it.",
            "L'adresse seule ne dit pas quel est ce script ; seul le dépensier le sait.",
            "العنوان وحده لا يقول ما ذلك النص؛ يعرفه المنفِق وحده.")
    )
    "P2TR" -> listOf(
        tr("Key path: a single Schnorr signature against the output key.",
            "Chemin de clé : une seule signature Schnorr sur la clé de sortie.",
            "مسار المفتاح: توقيع شنور واحد على مفتاح المخرَج."),
        tr("Script path: a tapscript leaf plus a control block proving it is in the tree.",
            "Chemin de script : une feuille tapscript et un bloc de contrôle prouvant sa place dans l'arbre.",
            "مسار النص: ورقة tapscript مع كتلة تحكّم تثبت موقعها في الشجرة."),
        tr("The output key commits to both, so the address cannot tell you which will be used.",
            "La clé de sortie engage les deux : l'adresse ne dit pas laquelle sera utilisée.",
            "مفتاح المخرَج يلتزم بكليهما، فالعنوان لا يكشف أيّهما سيُستعمل.")
    )
    else -> listOf(
        tr("Witness version ${kind.removePrefix("witness v")} is not defined by current consensus rules.",
            "La version de témoin ${kind.removePrefix("witness v")} n'est pas définie par les règles actuelles.",
            "إصدار الشاهد ${kind.removePrefix("witness v")} غير معرّف في قواعد الإجماع الحالية.")
    )
}

@Composable
private fun noteFor(kind: String, lang: Lang): String = tr(
    "Checksum verified on the device.",
    "Somme de contrôle vérifiée sur l'appareil.",
    "تم التحقق من مجموع التحقق على الجهاز."
)
