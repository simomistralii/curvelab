package dev.simomistralii.curvelab.ui

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import dev.simomistralii.curvelab.service.AttackService
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject
import kotlin.math.roundToLong

@Composable
fun AttacksScreen(model: AppModel) {
    val context = LocalContext.current
    var kind by remember { mutableStateOf("bsgs") }
    var bits by remember { mutableIntStateOf(24) }
    var job by remember { mutableStateOf(-1) }
    var running by remember { mutableStateOf(false) }
    var ops by remember { mutableStateOf(0L) }
    var table by remember { mutableStateOf(0) }
    var tableBytes by remember { mutableStateOf(0L) }
    var found by remember { mutableStateOf<Long?>(null) }
    var order by remember { mutableStateOf(0L) }
    var elapsed by remember { mutableStateOf(0L) }
    var expectedOps by remember { mutableStateOf(0.0) }
    var worstOps by remember { mutableStateOf(0.0) }
    var equation by remember { mutableStateOf("") }
    var failure by remember { mutableStateOf<String?>(null) }
    var background by remember { mutableStateOf(false) }
    val scroll = rememberScrollState()

    val maxBits = model.effort.maxBits
    LaunchedEffect(maxBits) { if (bits > maxBits) bits = maxBits }

    // A search at 30 bits runs for minutes with nothing to touch, so the screen
    // would dim and sleep and the foreground loop would stall. The flag is tied
    // to the run and cleared when the screen goes away, so it can never be left
    // on: a background run already has the service and needs no awake screen.
    val view = LocalView.current
    DisposableEffect(running, background) {
        view.keepScreenOn = running && !background
        onDispose { view.keepScreenOn = false }
    }

    // One buzz when a run ends, because the answer arrives while the phone is
    // face down on a desk.
    val haptics = LocalHapticFeedback.current

    // The background run posts a notification, which Android 13 and later will
    // not show unless this is granted. Asked at the moment it is needed.
    val askNotify = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { }

    val service by AttackService.progress.collectAsState()
    LaunchedEffect(service.running, service.ops) {
        if (background && service.job == job && service.job >= 0) {
            ops = service.ops
            found = service.found
            elapsed = service.elapsedMs
            if (service.done) {
                running = false
                background = false
                model.addRun(kind, bits, order, ops, elapsed, found, model.effort.label, found == null)
                haptics.performHapticFeedback(HapticFeedbackType.LongPress)
            }
        }
    }

    LaunchedEffect(running, job, background) {
        if (!running || job < 0 || background) return@LaunchedEffect
        val start = System.currentTimeMillis() - elapsed
        while (running && !background) {
            val r = withContext(Dispatchers.Default) {
                // ms= keeps one call working for a slice of time instead of a
                // fixed number of steps, so a search is paced by the phone
                // rather than by how often this loop comes round.
                Core.call(Native.OP_JOB_STEP, "job=$job|budget=${model.effort.burst}|ms=${model.effort.sliceMs}")
            }
            runCatching {
                val o = JSONObject(r)
                if (!o.optBoolean("ok", true)) {
                    failure = o.optString("error"); running = false; return@runCatching
                }
                ops = o.optLong("ops")
                table = o.optInt("table")
                tableBytes = o.optLong("table_bytes")
                if (!o.isNull("found")) found = o.optLong("found")
                elapsed = System.currentTimeMillis() - start
                if (o.optBoolean("done")) {
                    running = false
                    model.addRun(kind, bits, order, ops, elapsed, found, model.effort.label, found == null)
                    haptics.performHapticFeedback(HapticFeedbackType.LongPress)
                }
            }
            delay(1)
        }
    }

    val rate = if (elapsed > 0 && ops > 0) ops * 1000.0 / elapsed
        else model.measuredOpsPerSecond

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(tr("Toy attacks", "Attaques jouets", "هجمات على منحنيات صغيرة"),
            style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("On curves small enough to finish. Measured, not estimated.",
                "Sur des courbes assez petites pour finir. Mesuré, pas estimé.",
                "على منحنيات صغيرة تكفي للانتهاء. مقيسة لا مقدّرة."),
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        // These three wrap rather than run off the edge: "Force brute",
        // "BSGS" and "Kangaroo" together are wider than a 411 dp screen.
        ChipRow {
            FilterChip(selected = kind == "brute", onClick = { kind = "brute" }, colors = labChipColors(),
                label = { Text(tr("Brute", "Force brute", "قوة غاشمة")) })
            FilterChip(selected = kind == "bsgs", onClick = { kind = "bsgs" }, colors = labChipColors(),
                label = { Text("BSGS") })
            FilterChip(selected = kind == "kangaroo", onClick = { kind = "kangaroo" }, colors = labChipColors(),
                label = { Text("Kangaroo") })
        }

        Text(tr("Interval size", "Taille de l'intervalle", "حجم الفترة"),
            style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("$bits bit", style = MaterialTheme.typography.titleMedium, color = Mint,
                modifier = Modifier.width(78.dp))
            Slider(
                value = bits.toFloat(),
                onValueChange = { bits = it.roundToLong().toInt() },
                valueRange = Native.MIN_BITS.toFloat()..maxBits.toFloat(),
                steps = (maxBits - Native.MIN_BITS - 1).coerceAtLeast(0),
                enabled = !running,
                modifier = Modifier.weight(1f)
            )
        }
        Label(tr("8 to $maxBits bits at ${model.effort.label} effort. The engine itself stops at ${Native.MAX_BITS}.",
                "8 à $maxBits bits au niveau ${model.effort.label}. Le moteur lui-même s'arrête à ${Native.MAX_BITS}.",
                "من 8 إلى $maxBits بت عند مستوى ${model.effort.label}. والمحرّك نفسه يتوقّف عند ${Native.MAX_BITS}."))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !running, onClick = {
                failure = null
                val k = (1L..1_000_000L).random()
                val r = Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
                runCatching {
                    val o = JSONObject(r)
                    if (!o.optBoolean("ok")) {
                        failure = o.optString("error")
                        job = -1
                    } else {
                        job = o.optInt("job", -1)
                        order = o.optLong("order")
                        expectedOps = o.optDouble("expected_ops", 0.0)
                        worstOps = o.optDouble("worst_ops", 0.0)
                        tableBytes = o.optLong("table_bytes")
                        equation = o.optString("equation")
                        ops = 0L; table = 0; found = null; elapsed = 0
                        running = job >= 0
                    }
                }.onFailure { failure = it.message }
            }) { Text(tr("Run", "Lancer", "ابدأ")) }

            OutlinedButton(enabled = running, onClick = {
                running = false
                background = false
                AttackService.stop(context)
                if (job >= 0) Core.call(Native.OP_JOB_CANCEL, "job=$job")
            }) { Text(tr("Stop", "Arrêter", "إيقاف")) }
        }

        // Handing the same job to the service is what makes this "keep going"
        // rather than "start again": the operations already counted are kept.
        Row(verticalAlignment = Alignment.CenterVertically) {
            Switch(
                checked = background,
                enabled = running || background,
                onCheckedChange = { on ->
                    background = on
                    if (on) {
                        if (Build.VERSION.SDK_INT >= 33) askNotify.launch(Manifest.permission.POST_NOTIFICATIONS)
                        AttackService.start(context, job, kind, bits, model.effort.burst, model.effort.sliceMs)
                    } else {
                        AttackService.stop(context)
                        running = job >= 0
                    }
                }
            )
            Spacer(Modifier.width(10.dp))
            Text(tr("Keep running with the screen closed",
                    "Continuer écran éteint",
                    "واصل العمل والشاشة مغلقة"),
                style = MaterialTheme.typography.bodyMedium, color = Paper)
        }

        failure?.let {
            HonestyCard(tr("The engine said no", "Le moteur a refusé", "رفض المحرّك"), it, Rose)
        }

        AnimatedVisibility(visible = job >= 0 && expectedOps > 0) {
            Panel(accent = Violet) {
                SectionTitle(tr("Before it runs", "Avant l'exécution", "قبل التشغيل"), equation)
                KeyValue(tr("curve order", "ordre de la courbe", "رتبة المنحنى"), order.toString())
                KeyValue(tr("expected ops", "opérations attendues", "العمليات المتوقعة"), humanCount(expectedOps))
                KeyValue(tr("worst case", "pire cas", "أسوأ حالة"), humanCount(worstOps))
                KeyValue(tr("table", "table", "الجدول"), humanBytes(tableBytes))
                KeyValue(
                    tr("estimate", "estimation", "تقدير"),
                    if (rate > 0) humanSeconds(expectedOps / rate)
                    else tr("after one run", "après un premier essai", "بعد تشغيل أول")
                )
            }
        }

        Panel {
            SectionTitle(tr("Measured", "Mesuré", "المقيس"),
                if (job >= 0) humanCount(ops.toDouble()) else tr("not started", "pas encore lancé", "لم يبدأ"))
            val started = job >= 0
            KeyValue(tr("operations", "opérations", "العمليات"), if (started) ops.toString() else "—")
            KeyValue(tr("rate", "cadence", "المعدل"),
                if (started && rate > 0) "${humanCount(rate)}/s" else "—")
            KeyValue(tr("of expected", "de l'attendu", "من المتوقع"),
                if (started && expectedOps > 0) String.format("%.0f%%", 100.0 * ops / expectedOps) else "—")
            KeyValue(tr("table", "table", "الجدول"), if (started) table.toString() else "—")
            KeyValue(tr("elapsed", "durée", "المدة"), if (started) humanSeconds(elapsed / 1000.0) else "—")
            KeyValue(tr("found k", "k trouvé", "k الموجود"),
                found?.toString()
                    ?: if (running) tr("searching", "recherche", "جارٍ البحث")
                    else if (job >= 0) tr("not found", "non trouvé", "لم يُوجد") else "—")
            if (running) {
                Spacer(Modifier.height(8.dp))
                if (expectedOps > 0) {
                    LinearProgressIndicator(
                        progress = { (ops / expectedOps).toFloat().coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth()
                    )
                } else {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                }
            }
        }

        HonestyCard(
            tr("Why it stops at ${Native.MAX_BITS} bits", "Pourquoi ça s'arrête à ${Native.MAX_BITS} bits", "لماذا يتوقّف عند ${Native.MAX_BITS} بت"),
            tr("The engine carries one verified curve per size from 8 to ${Native.MAX_BITS} bits, and refuses " +
                    "anything larger instead of quietly handing back a smaller curve. Above about 48 bits the " +
                    "kangaroo is the only method that still finishes on a phone; ${Native.MAX_BITS} bits is " +
                    "roughly an hour or two of it.",
                "Le moteur porte une courbe vérifiée par taille, de 8 à ${Native.MAX_BITS} bits, et refuse " +
                    "au-delà au lieu de rendre discrètement une courbe plus petite. Au-dessus de 48 bits environ, " +
                    "le kangourou est la seule méthode qui finisse encore sur un téléphone ; ${Native.MAX_BITS} bits " +
                    "demandent une heure ou deux.",
                "يحمل المحرّك منحنى واحدًا موثّقًا لكل حجم من 8 إلى ${Native.MAX_BITS} بت، ويرفض ما فوق ذلك بدل أن " +
                    "يعيد منحنى أصغر بصمت. وفوق 48 بت تقريبًا يبقى الكنغر الطريقة الوحيدة التي تنتهي على هاتف، " +
                    "و${Native.MAX_BITS} بت تحتاج ساعة أو ساعتين."),
            Violet
        )
        HonestyCard(
            tr("This cannot touch a real key", "Ceci ne peut pas atteindre une vraie clé", "هذا لا يمسّ مفتاحًا حقيقيًا"),
            tr("A 256-bit curve needs about 2^128 group operations. At the rate this phone just measured that " +
                    "is far longer than the age of the universe, so no amount of phone, GPU or patience closes it. " +
                    "Each extra bit doubles the work for brute force and multiplies it by about 1.41 for the " +
                    "square-root methods: that is why 63 bits is minutes to hours and 256 bits is never.",
                "Une courbe de 256 bits demande environ 2^128 opérations de groupe. À la cadence que ce téléphone " +
                    "vient de mesurer, c'est bien plus long que l'âge de l'univers : ni le téléphone, ni le GPU, ni " +
                    "la patience n'y changent rien. Chaque bit de plus double le travail de la force brute et le " +
                    "multiplie par environ 1,41 pour les méthodes en racine carrée : voilà pourquoi 63 bits prennent " +
                    "des minutes à des heures, et 256 bits jamais.",
                "منحنى 256 بت يحتاج نحو 2^128 عملية زمرية. وبالمعدل الذي قاسه هذا الهاتف للتو، هذا أطول بكثير من " +
                    "عمر الكون، فلا الهاتف ولا كرت الرسوم ولا الصبر يقطعه. كل بت إضافي يضاعف عمل القوة الغاشمة " +
                    "ويضربه بنحو 1.41 في طرق الجذر التربيعي: لذلك 63 بت دقائق أو ساعات، و256 بت أبدًا.")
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
