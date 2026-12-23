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
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

@Composable
fun AttacksScreen(model: AppModel) {
    var kind by remember { mutableStateOf("bsgs") }
    var bits by remember { mutableIntStateOf(16) }
    var job by remember { mutableStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var ops by remember { mutableStateOf(0) }
    var table by remember { mutableStateOf(0) }
    var found by remember { mutableStateOf<Long?>(null) }
    var order by remember { mutableStateOf(0L) }
    var elapsed by remember { mutableStateOf(0L) }
    var theory by remember { mutableStateOf(0.0) }
    val scroll = rememberScrollState()

    LaunchedEffect(running, job) {
        if (!running || job < 0) return@LaunchedEffect
        val start = System.currentTimeMillis()
        while (running) {
            val r = withContext(Dispatchers.Default) {
                Core.call(Native.OP_JOB_STEP, "job=$job|budget=${48 * model.effort.threads}")
            }
            runCatching {
                val o = JSONObject(r)
                ops = o.optInt("ops")
                table = o.optInt("table")
                if (!o.isNull("found")) found = o.optLong("found")
                elapsed = System.currentTimeMillis() - start
                if (o.optBoolean("done")) {
                    running = false
                    model.addRun(kind, bits, order, ops.toLong(), System.currentTimeMillis() - start,
                        found, model.effort.label, found == null)
                }
            }
            delay(16)
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Toy attacks", "Attaques jouets", "هجمات على منحنيات صغيرة"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("On curves small enough to finish. Measured, not estimated.",
                "Sur des courbes assez petites pour finir. Mesuré, pas estimé.",
                "على منحنيات صغيرة تكفي للانتهاء. مقيسة لا مقدّرة."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(selected = kind == "brute", onClick = { kind = "brute" }, label = { Text(tr("Brute", "Force brute", "قوة غاشمة")) })
            FilterChip(selected = kind == "bsgs", onClick = { kind = "bsgs" }, label = { Text("BSGS") })
            FilterChip(selected = kind == "kangaroo", onClick = { kind = "kangaroo" }, label = { Text("Kangaroo") })
        }
        Text(tr("Interval size", "Taille de l'intervalle", "حجم الفترة"), style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(12, 14, 16, 18, 20).forEach { b ->
                FilterChip(
                    selected = bits == b,
                    onClick = { bits = b },
                    enabled = b <= model.effort.maxBits,
                    label = { Text("$b bit") }
                )
            }
        }
        Label(tr("Cap at ${model.effort.maxBits} bits at ${model.effort.label} effort",
                "Plafond ${model.effort.maxBits} bits au niveau ${model.effort.label}",
                "الحد ${model.effort.maxBits} بت عند مستوى ${model.effort.label}"))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !running, onClick = {
                val k = (1..1000).random().toLong()
                val r = Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
                val o = JSONObject(r)
                job = o.optInt("job", -1)
                order = o.optLong("order")
                ops = 0; table = 0; found = null; elapsed = 0
                theory = 2.0 * Math.sqrt(order.toDouble())
                running = job >= 0
            }) { Text(tr("Run", "Lancer", "ابدأ")) }
            OutlinedButton(enabled = running, onClick = {
                running = false
                if (job >= 0) Core.call(Native.OP_JOB_CANCEL, "job=$job")
            }) { Text(tr("Stop", "Arrêter", "إيقاف")) }
        }

        Panel {
            SectionTitle(tr("Measured", "Mesuré", "المقيس"), if (job >= 0) "$ops" else tr("not started", "pas encore lancé", "لم يبدأ"))
            val started = job >= 0
            KeyValue(tr("curve order", "ordre de la courbe", "رتبة المنحنى"), if (started) order.toString() else "—")
            KeyValue(tr("theory 2·sqrt(n)", "théorie 2·sqrt(n)", "النظري 2·sqrt(n)"), if (started) String.format("%.0f", theory) else "—")
            KeyValue(tr("table", "table", "الجدول"), if (started) table.toString() else "—")
            KeyValue(tr("elapsed", "durée", "المدة"), if (started) "$elapsed ms" else "—")
            KeyValue(tr("found k", "k trouvé", "k الموجود"), found?.toString() ?: if (running) tr("searching", "recherche", "جارٍ البحث") else if (job >= 0) tr("not found", "non trouvé", "لم يُوجد") else "—")
        }

        HonestyCard(
            tr("This cannot touch a real key", "Ceci ne peut pas atteindre une vraie clé", "هذا لا يمسّ مفتاحًا حقيقيًا"),
            tr("A 256-bit curve needs about 2^128 group operations. At a billion per second that is " +
                    "longer than the age of the universe, so no amount of phone, GPU or patience closes it. " +
                    "These attacks finish here only because the curves are 12 to 20 bits.",
                "Une courbe de 256 bits demande environ 2^128 opérations de groupe. À un milliard par seconde, " +
                    "c'est plus long que l'âge de l'univers : ni le téléphone, ni le GPU, ni la patience n'y " +
                    "changent rien. Ces attaques aboutissent seulement parce que les courbes font 12 à 20 bits.",
                "منحنى 256 بت يحتاج نحو 2^128 عملية زمرية. وبمليار عملية في الثانية، هذا أطول من عمر الكون، " +
                    "فلا الهاتف ولا كرت الرسوم ولا الصبر يقطعه. هذه الهجمات تنتهي فقط لأن المنحنيات بين 12 و20 بت.")
        )
        HonestyCard(
            tr("Why the GPU is not used", "Pourquoi le GPU n'est pas utilisé", "لماذا لا يُستخدم كرت الرسوم"),
            tr("Sequential big-integer work is the wrong shape for a GPU: each step depends on the last, " +
                    "so thousands of shader cores would sit idle. The GPU here draws the interface only.",
                "Le calcul séquentiel sur grands entiers ne convient pas au GPU : chaque étape dépend de la " +
                    "précédente, donc des milliers de cœurs resteraient inactifs. Ici le GPU ne dessine que l'interface.",
                "الحساب المتسلسل على الأعداد الكبيرة لا يناسب كرت الرسوم: كل خطوة تعتمد على ما قبلها، فتبقى آلاف " +
                    "الأنوية عاطلة. وهنا يرسم الكرت الواجهة فقط."),
            Violet
        )
    }
}
