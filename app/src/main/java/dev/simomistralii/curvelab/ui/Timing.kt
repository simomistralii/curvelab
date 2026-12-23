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
fun TimingScreen(model: AppModel) {
    var job by remember { mutableStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var samples by remember { mutableStateOf(0) }
    var t by remember { mutableStateOf(0.0) }
    var meanA by remember { mutableStateOf(0.0) }
    var meanB by remember { mutableStateOf(0.0) }
    var limitNs by remember { mutableStateOf(0.0) }
    var limitFrac by remember { mutableStateOf(0.0) }
    var target by remember { mutableStateOf(0) }
    val scroll = rememberScrollState()

    LaunchedEffect(running, job) {
        if (!running || job < 0) return@LaunchedEffect
        while (running) {
            val r = withContext(Dispatchers.Default) { Core.call(Native.OP_JOB_STEP, "job=$job|budget=64") }
            runCatching {
                val o = JSONObject(r)
                samples = o.optInt("samples")
                t = o.optDouble("t", 0.0)
                meanA = o.optDouble("meanA", 0.0)
                meanB = o.optDouble("meanB", 0.0)
                limitNs = o.optDouble("limitNs", 0.0)
                limitFrac = o.optDouble("limitFrac", 0.0)
                if (o.optBoolean("done")) running = false
            }
            delay(16)
        }
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Timing", "Temps d'exécution", "قياس الزمن"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("Two classes of the same operation, measured and compared. The result is a detection limit, not a pass mark.",
            "Deux classes de la même opération, mesurées et comparées. Le résultat est une limite de détection, pas une note de passage.",
            "صنفان من العملية نفسها، يُقاسان ويُقارنان. والنتيجة حدّ كشف، لا حكم نجاح أو فشل."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        Button(enabled = !running, onClick = {
            target = model.effort.timingSamples
            val r = Core.call(Native.OP_TIMING_NEW, "samples=$target|bits=16")
            job = JSONObject(r).optInt("job", -1)
            samples = 0; t = 0.0; running = job >= 0
        }) { Text(tr("Measure at ${model.effort.label} (${model.effort.timingSamples} samples)",
                "Mesurer au niveau ${model.effort.label} (${model.effort.timingSamples} échantillons)",
                "قِس عند مستوى ${model.effort.label} (${model.effort.timingSamples} عيّنة)")) }

        Panel {
            SectionTitle(tr("Result", "Résultat", "النتيجة"), if (running) tr("measuring", "mesure en cours", "جارٍ القياس") else tr("settled", "stabilisé", "مستقر"))
            KeyValue(tr("samples", "échantillons", "العيّنات"), "$samples / $target")
            KeyValue(tr("mean fixed", "moyenne fixe", "المتوسط الثابت"), String.format("%.1f ns", meanA))
            KeyValue(tr("mean varying", "moyenne variable", "المتوسط المتغيّر"), String.format("%.1f ns", meanB))
            KeyValue(tr("Welch t", "t de Welch", "قيمة تي ويلش"), String.format("%.2f", t))
            KeyValue(tr("detection limit", "limite de détection", "حدّ الكشف"), String.format("%.2f ns (%.2f%%)", limitNs, limitFrac * 100))
        }

        HonestyCard(
            tr("What this screen does not see", "Ce que cet écran ne voit pas", "ما لا تراه هذه الشاشة"),
            tr("This is a two-class Welch t test in the spirit of dudect, not the full protocol. It does not " +
                    "replicate a finding in fresh runs, it does not subtract a local median before measuring, " +
                    "it times no control operations, and its detection limit is computed from the two classes' " +
                    "own variance rather than measured by inserting known delays. A result here is one run on " +
                    "one core with no pinning and no control of the clock speed.",
                "Ceci est un test t de Welch à deux classes dans l'esprit de dudect, pas le protocole complet. " +
                    "Il ne reproduit pas un résultat dans de nouvelles exécutions, ne soustrait pas de médiane " +
                    "locale avant la mesure, ne chronomètre aucune opération témoin, et sa limite de détection " +
                    "est calculée depuis la variance des deux classes plutôt que mesurée en insérant des retards " +
                    "connus. Un résultat ici, c'est une exécution sur un cœur, sans épinglage ni contrôle de la fréquence.",
                "هذا اختبار تي ويلش بفئتين على نهج dudect، لا البروتوكول الكامل. فهو لا يعيد التحقّق في تشغيلات " +
                    "جديدة، ولا يطرح وسيطًا محليًا قبل القياس، ولا يقيس عمليات ضابطة، وحدّ الكشف فيه محسوب من تباين " +
                    "الفئتين لا مقيس بإدخال تأخيرات معلومة. والنتيجة هنا تشغيل واحد على نواة واحدة، بلا تثبيت ولا تحكّم في التردد."),
            Amber
        )
        HonestyCard(
            tr("What this number means", "Ce que ce nombre veut dire", "ماذا يعني هذا الرقم"),
            tr("A timing difference smaller than the detection limit could not have been seen with this " +
                    "many samples, so it says nothing either way. A |t| above 4.5 means a difference was " +
                    "measured, not that the code is safe. Raise the sample count to lower the limit.",
                "Un écart de temps plus petit que la limite de détection n'aurait pas pu être vu avec ce " +
                    "nombre d'échantillons : il ne dit rien dans un sens ni dans l'autre. Un |t| au-dessus de 4,5 " +
                    "signifie qu'un écart a été mesuré, pas que le code est sûr. Augmenter le nombre " +
                    "d'échantillons abaisse la limite.",
                "فرق زمني أصغر من حدّ الكشف لا يمكن رؤيته بهذا العدد من العيّنات، فلا يقول شيئًا في أي اتجاه. " +
                    "وقيمة |t| فوق 4.5 تعني أن فرقًا قيس، لا أن الشيفرة آمنة. وزيادة العيّنات تخفض الحدّ.")
        )
        HonestyCard(
            tr("This implementation is not constant-time", "Cette implémentation n'est pas à temps constant", "هذا التطبيق ليس ثابت الزمن"),
            tr("The scalar multiplication branches on the scalar and indexes a table, so a difference is " +
                    "expected here. That is the method working: it detects the leak it is pointed at.",
                "La multiplication scalaire branche selon le scalaire et indexe une table, donc un écart est " +
                    "attendu ici. C'est la méthode qui fonctionne : elle détecte la fuite qu'on lui indique.",
                "الضرب القياسي يتفرّع حسب القيمة ويستعمل جدولًا، لذا يُتوقّع فرق هنا. وهذا هو عمل الطريقة: " +
                    "تكشف التسرّب الذي تُوجَّه إليه."),
            Violet
        )
    }
}
