package dev.simomistralii.curvelab.ui

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/**
 * The timing measurement.
 *
 * This screen used to carry a card listing four things the measurement did not
 * do: it did not replicate a finding, it timed no control operations, it
 * computed its detection limit instead of measuring what it could detect, and
 * it dropped no outliers. All four are now done, so the screen reports controls
 * and repetitions rather than one number, and says plainly when a run is not
 * worth reading.
 */
@Composable
fun TimingScreen(model: AppModel) {
    var job by remember { mutableIntStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var reps by remember { mutableIntStateOf(5) }
    var crop by remember { mutableStateOf(0.95) }
    var out by remember { mutableStateOf<JSONObject?>(null) }
    var setup by remember { mutableStateOf<JSONObject?>(null) }
    var csv by remember { mutableStateOf("") }
    var saved by remember { mutableStateOf<String?>(null) }

    val scroll = rememberScrollState()
    val context = LocalContext.current
    val view = LocalView.current
    val scope = rememberCoroutineScope()

    // The effort level's sample budget is spread over the repetitions rather
    // than paid for each of them: four classes already cost twice what the old
    // two did, and five repetitions of the full budget would turn a one-minute
    // measurement into ten. Each repetition is therefore smaller, and so has a
    // coarser limit of its own; replication is what is traded for that.
    val perClass = (model.effort.timingSamples / reps).coerceAtLeast(64)

    val wroteIt = tr("Saved.", "Enregistré.", "حُفظ.")
    val didNot = tr("Could not write the file.", "Impossible d'écrire le fichier.", "تعذّرت كتابة الملف.")

    // A timing run is the one place where the screen going to sleep would
    // change the number, since the clock slows with it.
    DisposableEffect(running) {
        view.keepScreenOn = running
        onDispose { view.keepScreenOn = false }
    }

    val export = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/csv")) { uri ->
        if (uri != null && csv.isNotEmpty()) {
            saved = runCatching {
                context.contentResolver.openOutputStream(uri)?.use { it.write(csv.toByteArray()) }
                wroteIt
            }.getOrElse { didNot }
        }
    }

    LaunchedEffect(running, job) {
        if (!running || job < 0) return@LaunchedEffect
        while (running) {
            val r = withContext(Dispatchers.Default) {
                Core.call(Native.OP_JOB_STEP, "job=$job|budget=64|ms=120")
            }
            runCatching {
                val o = JSONObject(r)
                out = o
                if (o.optBoolean("done")) {
                    csv = o.optString("csv")
                    running = false
                }
            }
            delay(16)
        }
    }

    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)
    ) {
        Text(tr("Timing", "Temps d'exécution", "قياس الزمن"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(
            tr("Four classes of the same operation, measured together, cropped, and repeated. Two of the four are controls, so a null result can be told apart from a broken measurement.",
                "Quatre classes de la même opération, mesurées ensemble, rognées, puis répétées. Deux des quatre sont des témoins, donc un résultat nul se distingue d'une mesure cassée.",
                "أربعة أصناف من العملية نفسها، تُقاس معًا وتُقلَّم ثم تُكرَّر. واثنان منها ضابطان، فتُميَّز النتيجة الصفرية عن القياس المعطوب."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant
        )

        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Label(tr("repetitions", "répétitions", "التكرارات"))
            listOf(3, 5, 10).forEach { n ->
                FilterChip(selected = reps == n, onClick = { reps = n }, enabled = !running,
                    label = { Text("$n") })
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) {
            Label(tr("keep the fastest", "garder les plus rapides", "أبقِ الأسرع"))
            listOf(1.0, 0.95, 0.9).forEach { c ->
                FilterChip(selected = crop == c, onClick = { crop = c }, enabled = !running,
                    label = { Text("${(c * 100).toInt()}%") })
            }
        }

        Button(enabled = !running, onClick = {
            saved = null; csv = ""; out = null
            // Creating the job measures a field multiplication and a scalar
            // multiplication to size the positive control, which is tens of
            // thousands of operations: off the main thread, or the button
            // freezes before the run even starts.
            scope.launch {
                val r = withContext(Dispatchers.Default) {
                    Core.call(
                        Native.OP_TIMING_NEW,
                        "samples=$perClass|reps=$reps|crop=$crop"
                    )
                }
                val o = runCatching { JSONObject(r) }.getOrNull()
                setup = o
                job = o?.optInt("job", -1) ?: -1
                running = job >= 0
            }
        }) {
            Text(tr("Measure: $reps × $perClass samples per class",
                "Mesurer : $reps × $perClass échantillons par classe",
                "قِس: $reps × $perClass عيّنة لكل صنف"))
        }

        setup?.let { s ->
            Label(
                tr("Positive control: ${s.optInt("extra_fmuls")} extra field multiplications, measured at ${String.format("%.1f", s.optDouble("expected_effect_ns"))} ns.",
                    "Témoin positif : ${s.optInt("extra_fmuls")} multiplications de corps en plus, mesurées à ${String.format("%.1f", s.optDouble("expected_effect_ns"))} ns.",
                    "الضابط الموجب: ${s.optInt("extra_fmuls")} ضربًا إضافيًا في الحقل، مقيسة بـ ${String.format("%.1f", s.optDouble("expected_effect_ns"))} نانوثانية.")
            )
        }

        out?.let { o ->
            val repsDone = o.optInt("reps_done")
            val repsTarget = o.optInt("reps", reps)
            val crossed = o.optInt("crossed")
            val negative = o.optInt("negative_crossed")
            val positive = o.optInt("positive_detected")
            val trust = o.optBoolean("trustworthy")
            val threshold = o.optDouble("threshold", 4.5)

            if (running) {
                LinearProgressIndicator(
                    progress = {
                        val perRep = o.optInt("per_class", 1).coerceAtLeast(1)
                        ((repsDone * perRep + o.optInt("samples")).toFloat() /
                            (repsTarget * perRep).toFloat()).coerceIn(0f, 1f)
                    },
                    modifier = Modifier.fillMaxWidth()
                )
            }

            Panel(accent = if (!running && !trust) Rose else Mint) {
                SectionTitle(
                    tr("Result", "Résultat", "النتيجة"),
                    if (running) tr("$repsDone of $repsTarget", "$repsDone sur $repsTarget", "$repsDone من $repsTarget")
                    else tr("settled", "stabilisé", "مستقر")
                )
                KeyValue(tr("median |t|", "|t| médian", "وسيط |t|"), String.format("%.2f", o.optDouble("median_t")))
                KeyValue(tr("crossed", "dépassements", "التجاوزات"),
                    "$crossed / $repsDone " + tr("reps", "répét.", "تكرار"))
                KeyValue(tr("threshold", "seuil", "العتبة"), String.format("%.1f", threshold))
                KeyValue(tr("detection limit", "limite de détection", "حدّ الكشف"),
                    String.format("%.1f ns (%.3f%%)", o.optDouble("limitNs"), o.optDouble("limitFrac") * 100))
                KeyValue(tr("mean", "moyenne", "المتوسط"), String.format("%.0f ns", o.optDouble("meanNs")))
                KeyValue(tr("cropped", "rognés", "المقلَّم"), "${o.optInt("dropped")}")
            }

            Panel(accent = if (negative == 0) Mint else Rose) {
                SectionTitle(tr("Negative control", "Témoin négatif", "الضابط السالب"),
                    "$negative / $repsDone")
                Text(
                    if (negative == 0)
                        tr("Two classes doing identical work stayed below the threshold in every repetition, so the measurement is not inventing differences.",
                            "Deux classes faisant un travail identique sont restées sous le seuil à chaque répétition : la mesure n'invente pas d'écarts.",
                            "صنفان يؤدّيان العمل نفسه بقيا تحت العتبة في كل تكرار، فالقياس لا يختلق فروقًا.")
                    else
                        tr("Two classes doing identical work crossed the threshold. That is the measurement, not the code: this device was too noisy during the run, so read nothing into the result above.",
                            "Deux classes faisant un travail identique ont dépassé le seuil. C'est la mesure, pas le code : cet appareil était trop bruyant pendant l'exécution, ne lisez rien dans le résultat ci-dessus.",
                            "صنفان يؤدّيان العمل نفسه تجاوزا العتبة. وهذا من القياس لا من الشيفرة: كان الجهاز صاخبًا أثناء التشغيل، فلا تقرأ شيئًا في النتيجة أعلاه."),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.88f)
                )
            }

            Panel(accent = if (positive * 2 > repsDone) Mint else Amber) {
                SectionTitle(tr("Positive control", "Témoin positif", "الضابط الموجب"),
                    "$positive / $repsDone")
                KeyValue(tr("inserted", "inséré", "المُدخَل"),
                    String.format("%.1f ns", o.optDouble("expected_effect_ns")))
                KeyValue(tr("measured", "mesuré", "المقيس"),
                    String.format("%.1f ns", o.optDouble("positive_effect_ns")))
                Text(
                    if (positive * 2 > repsDone)
                        tr("A known difference was inserted and found, so this run could see a difference of about that size.",
                            "Un écart connu a été inséré et retrouvé : cette exécution pouvait donc voir un écart de cet ordre.",
                            "أُدخل فرق معلوم ووُجد، فهذا التشغيل كان قادرًا على رؤية فرق بهذا الحجم.")
                    else
                        tr("A known difference was inserted and mostly not found, so this run could not have seen a leak of that size either. Raise the samples or the repetitions.",
                            "Un écart connu a été inséré et surtout pas retrouvé : cette exécution n'aurait pas vu non plus une fuite de cette taille. Augmentez les échantillons ou les répétitions.",
                            "أُدخل فرق معلوم ولم يُوجد غالبًا، فهذا التشغيل ما كان ليرى تسرّبًا بهذا الحجم. ارفع العيّنات أو التكرارات."),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurface.copy(alpha = 0.88f)
                )
            }

            val rows = o.optJSONArray("rows")
            if (rows != null && rows.length() > 0) {
                Panel(accent = Violet) {
                    SectionTitle(tr("Every repetition", "Chaque répétition", "كل تكرار"), "${rows.length()}")
                    for (i in 0 until rows.length()) {
                        val r = rows.optJSONObject(i) ?: continue
                        Ltr {
                            Mono(
                                String.format(
                                    "#%-2d  t=%+8.2f   control=%+6.2f   positive=%+8.2f",
                                    r.optInt("rep"), r.optDouble("t"),
                                    r.optDouble("negative_t"), r.optDouble("positive_t")
                                ), 10
                            )
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                    OutlinedButton(onClick = { export.launch("curvelab-timing.csv") }) {
                        Text(tr("Export CSV", "Exporter en CSV", "تصدير CSV"))
                    }
                    saved?.let { Text(it, style = MaterialTheme.typography.labelMedium, color = Mint) }
                }
            }

            if (!running && repsDone > 0) {
                HonestyCard(
                    tr("What this run says", "Ce que dit cette exécution", "ما يقوله هذا التشغيل"),
                    if (!trust)
                        tr("Nothing about the operation. Either the negative control crossed or the positive control was missed, which makes this a statement about the device, not the code. Run it again on an idle phone.",
                            "Rien sur l'opération. Soit le témoin négatif a dépassé le seuil, soit le témoin positif a été manqué : c'est donc un constat sur l'appareil, pas sur le code. Relancez sur un téléphone au repos.",
                            "لا شيء عن العملية. فإما تجاوز الضابط السالب العتبة وإما فات الضابط الموجب، فهذا قول عن الجهاز لا عن الشيفرة. أعد التشغيل على هاتف خامل.")
                    else
                        tr("$crossed of $repsDone repetitions measured a difference above the threshold, with the controls behaving. A difference smaller than the detection limit could not have been seen, so it says nothing either way. Crossing the threshold means a difference was measured, not that the code is unsafe, and staying below it does not mean the code is safe.",
                            "$crossed répétitions sur $repsDone ont mesuré un écart au-dessus du seuil, avec des témoins corrects. Un écart plus petit que la limite de détection n'aurait pas pu être vu : il ne dit rien dans un sens ni dans l'autre. Dépasser le seuil signifie qu'un écart a été mesuré, pas que le code est dangereux, et rester en dessous ne veut pas dire qu'il est sûr.",
                            "$crossed من $repsDone تكرارًا قاست فرقًا فوق العتبة، والضابطان سليمان. وفرق أصغر من حدّ الكشف ما كان ليُرى، فلا يقول شيئًا في أي اتجاه. وتجاوز العتبة يعني أن فرقًا قيس، لا أن الشيفرة غير آمنة، والبقاء تحتها لا يعني أنها آمنة."),
                    if (trust) Amber else Rose
                )
            }
        }

        HonestyCard(
            tr("How the four classes are built", "Comment les quatre classes sont construites", "كيف تُبنى الأصناف الأربعة"),
            tr("A is one fixed scalar. B is a varying scalar, and A against B is the question. C repeats A's work exactly, so A against C must show nothing. D is A's work plus a known number of field multiplications, timed beforehand, so A against D must show something. One sample of each is taken per step, so whatever the phone was doing lands on all four alike, and each pair is cropped at a percentile of its own pooled samples before the test, the same cut on both sides.",
                "A est un scalaire fixe. B est un scalaire variable, et A contre B est la question. C refait exactement le travail de A, donc A contre C ne doit rien montrer. D fait le travail de A plus un nombre connu de multiplications de corps, chronométrées au préalable, donc A contre D doit montrer quelque chose. Un échantillon de chaque est pris par étape, donc ce que faisait le téléphone touche les quatre de la même façon, et chaque paire est rognée à un centile de ses propres échantillons réunis avant le test, la même coupe des deux côtés.",
                "A سلّم ثابت. وB سلّم متغيّر، وA مقابل B هو السؤال. وC يعيد عمل A تمامًا، فـ A مقابل C يجب ألّا يُظهر شيئًا. وD عمل A مع عدد معلوم من الضرب في الحقل، مقيس سلفًا، فـ A مقابل D يجب أن يُظهر شيئًا. وتُؤخذ عيّنة من كل صنف في كل خطوة، فما كان الهاتف يفعله يطال الأربعة سواء، وتُقلَّم كل زوج عند مئين من عيّناته المجمَّعة قبل الاختبار، بالقطع نفسه على الجانبين."),
            Violet
        )
        HonestyCard(
            tr("This implementation is not constant-time", "Cette implémentation n'est pas à temps constant", "هذا التطبيق ليس ثابت الزمن"),
            tr("The scalar multiplication measured here branches on the scalar and indexes a table, so a difference is expected. That is the method working: it finds the leak it is pointed at. Anything that multiplies a private key uses the constant-time path instead.",
                "La multiplication scalaire mesurée ici branche selon le scalaire et indexe une table, donc un écart est attendu. C'est la méthode qui fonctionne : elle trouve la fuite qu'on lui indique. Tout ce qui multiplie une clé privée emprunte le chemin à temps constant.",
                "الضرب القياسي المقيس هنا يتفرّع حسب السلّم ويستعمل جدولًا، فالفرق متوقّع. وهذا عمل الطريقة: تجد التسرّب الذي تُوجَّه إليه. وكل ما يضرب مفتاحًا خاصًا يسلك المسار الثابت الزمن."),
            Violet
        )
        Label(
            tr("One core, no pinning, no control of the clock speed. A phone is not a bench.",
                "Un cœur, sans épinglage ni contrôle de la fréquence. Un téléphone n'est pas un banc d'essai.",
                "نواة واحدة، بلا تثبيت ولا تحكّم في التردد. والهاتف ليس منصة قياس.")
        )
    }
}
