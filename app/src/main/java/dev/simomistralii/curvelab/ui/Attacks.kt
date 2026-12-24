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
import androidx.compose.material.icons.filled.Bolt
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
    // A run on secp256k1 answers with a 256-bit key, which no Long holds, so
    // the answer and the key the run hid both travel as hex.
    var foundHex by remember { mutableStateOf<String?>(null) }
    var keyHex by remember { mutableStateOf("") }
    // Which curve the search walks. It opens on secp256k1: the lab is about
    // real keys, and a screen that opened on a 20-bit curve read as though the
    // app could not go further.
    var onK1 by remember { mutableStateOf(true) }
    var order by remember { mutableStateOf(0L) }
    var elapsed by remember { mutableStateOf(0L) }
    var expectedOps by remember { mutableStateOf(0.0) }
    var worstOps by remember { mutableStateOf(0.0) }
    var equation by remember { mutableStateOf("") }
    var failure by remember { mutableStateOf<String?>(null) }
    var background by remember { mutableStateOf(false) }
    // What the size under the slider would cost, quoted by the core at every
    // size including the ones it will never run.
    var quote by remember { mutableStateOf<JSONObject?>(null) }
    val scroll = rememberScrollState()

    val maxBits = model.effort.maxBits
    // The slider is no longer clamped to the effort level: a size above the
    // ceiling is a question the screen can answer, just not run.
    //
    // Two different things used to be one. A search ENDS only below the
    // ceiling, whichever curve it walks. A search can START on secp256k1 at
    // any size, because there the curve is always 256 bits and the slider sets
    // how wide an interval the key was drawn from: a wide one simply never
    // finishes, and the screen says so rather than refusing.
    val finishes = bits <= maxBits
    val canStart = onK1 || finishes
    val minBits = if (onK1) 1 else Native.MIN_BITS

    LaunchedEffect(bits, kind) {
        val r = withContext(Dispatchers.Default) {
            Core.call(Native.OP_COST, "kind=$kind|bits=$bits")
        }
        quote = runCatching { JSONObject(r) }.getOrNull()
    }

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
            if (onK1) foundHex = service.foundHex else found = service.found
            elapsed = service.elapsedMs
            if (service.done) {
                running = false
                background = false
                model.addRun(kind, bits, order, ops, elapsed, found, model.effort.label,
                    capped = found == null && foundHex == null,
                    curve = if (onK1) "secp256k1" else "toy", foundHex = foundHex)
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
                if (!o.isNull("found")) {
                    if (onK1) foundHex = o.optString("found") else found = o.optLong("found")
                }
                elapsed = System.currentTimeMillis() - start
                if (o.optBoolean("done")) {
                    running = false
                    model.addRun(kind, bits, order, ops, elapsed, found, model.effort.label,
                        capped = found == null && foundHex == null,
                        curve = if (onK1) "secp256k1" else "toy", foundHex = foundHex)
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
        ScreenHeader(
            Icons.Filled.Bolt,
            tr("Attacks", "Attaques", "هجمات"),
            if (onK1)
                tr("Running on secp256k1, a 256-bit curve: the same group that holds real keys. The slider sets how wide an interval the key was drawn from.",
                    "Sur secp256k1, une courbe de 256 bits : le groupe même qui porte les vraies clés. Le curseur donne la largeur de l'intervalle d'où la clé a été tirée.",
                    "على secp256k1، منحنى من 256 بت: الزمرة نفسها التي تحمل المفاتيح الحقيقية. والمنزلق يحدّد عرض الفترة التي سُحب منها المفتاح.")
            else
                tr("Running on a toy curve, small enough that the search covers the whole group and ends.",
                    "Sur une courbe jouet, assez petite pour que la recherche couvre le groupe entier et se termine.",
                    "على منحنى صغير، صغير بما يكفي ليغطي البحث الزمرة كلها وينتهي."),
            Amber
        )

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

        // Which curve the walk happens on. This is the answer to the app
        // reading as though it stopped at 63 bits: it never did for the rest of
        // the app, and now it does not here either.
        ChipRow {
            FilterChip(selected = !onK1, onClick = { if (!running) { onK1 = false; bits = bits.coerceIn(Native.MIN_BITS, Native.MAX_QUOTED_BITS) } },
                colors = labChipColors(),
                label = { Text(tr("Toy curve", "Courbe jouet", "منحنى صغير")) })
            FilterChip(selected = onK1, onClick = { if (!running) onK1 = true },
                colors = labChipColors(),
                label = { Text(tr("secp256k1 · 256 bit", "secp256k1 · 256 bits", "secp256k1 · 256 بت")) })
        }
        Label(
            if (onK1)
                tr("The curve is 256 bits, always. The slider is how wide an interval the key was drawn from.",
                    "La courbe fait 256 bits, toujours. Le curseur donne la largeur de l'intervalle d'où la clé a été tirée.",
                    "المنحنى 256 بت دائمًا. والمنزلق يحدّد عرض الفترة التي سُحب منها المفتاح.")
            else
                tr("A small curve, so the search ends and the whole group is the search space.",
                    "Une petite courbe : la recherche se termine et l'espace de recherche est le groupe entier.",
                    "منحنى صغير: البحث ينتهي وفضاء البحث هو الزمرة كلها.")
        )

        Text(
            if (onK1)
                tr("Curve 256 bit · key's interval", "Courbe 256 bits · intervalle de la clé",
                    "منحنى 256 بت · فترة المفتاح")
            else
                tr("Toy curve · whole group", "Courbe jouet · groupe entier", "منحنى صغير · الزمرة كلها"),
            style = MaterialTheme.typography.labelMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("$bits bit", style = MaterialTheme.typography.titleMedium, color = Mint,
                modifier = Modifier.width(78.dp))
            Slider(
                value = bits.toFloat(),
                onValueChange = { bits = it.roundToLong().toInt() },
                valueRange = minBits.toFloat()..Native.MAX_QUOTED_BITS.toFloat(),
                enabled = !running,
                modifier = Modifier.weight(1f),
                colors = SliderDefaults.colors(
                    thumbColor = if (finishes) Mint else Rose,
                    activeTrackColor = if (finishes) Mint else Rose,
                )
            )
        }
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            // The three sizes worth jumping to: the smallest that finishes, the
            // largest this effort level will run, and the one a real key uses.
            listOf(
                minBits to tr("smallest", "le plus petit", "الأصغر"),
                maxBits to tr("runs here", "tourne ici", "يعمل هنا"),
                Native.MAX_QUOTED_BITS to tr("a real key", "une vraie clé", "مفتاح حقيقي"),
            ).forEach { (b, caption) ->
                AssistChip(
                    onClick = { if (!running) bits = b },
                    label = { Text("$b · $caption", style = MaterialTheme.typography.labelSmall) }
                )
            }
        }
        Label(
            if (finishes)
                tr("A search ends up to $maxBits bits at ${model.effort.label} effort.",
                    "Une recherche se termine jusqu'à $maxBits bits au niveau ${model.effort.label}.",
                    "ينتهي البحث حتى $maxBits بت عند مستوى ${model.effort.label}.")
            else if (onK1)
                tr("This starts and runs on the real curve, and does not end: past $maxBits bits the cost below is arithmetic on the rate this phone reached, not a measurement of this size.",
                    "Ceci démarre et tourne sur la vraie courbe, et ne se termine pas : au-delà de $maxBits bits, le coût ci-dessous est de l'arithmétique sur la vitesse atteinte par ce téléphone, pas une mesure de cette taille.",
                    "هذا يبدأ ويعمل على المنحنى الحقيقي ولا ينتهي: فوق $maxBits بت تكون التكلفة أدناه حسابًا على السرعة التي بلغها هذا الهاتف، لا قياسًا لهذا الحجم.")
            else
                tr("Past $maxBits bits no toy curve runs here. The cost below is arithmetic on this phone's measured rate, not a measurement of this size.",
                    "Au-delà de $maxBits bits, aucune courbe jouet ne tourne ici. Le coût ci-dessous est de l'arithmétique sur la vitesse mesurée de ce téléphone, pas une mesure de cette taille.",
                    "فوق $maxBits بت لا يعمل هنا أي منحنى صغير. والتكلفة أدناه حساب على السرعة المقيسة لهذا الهاتف، لا قياس لهذا الحجم.")
        )

        // The quote. It is the same formulas on both sides of the ceiling, so
        // the numbers do not jump when the slider crosses it.
        quote?.takeIf { it.optBoolean("ok") }?.let { q ->
            val expected = q.optDouble("expected_ops", 0.0)
            val seconds = if (rate > 0) expected / rate else Double.NaN
            Panel(accent = if (finishes) Mint else Rose) {
                SectionTitle(
                    tr("What $bits bits would take", "Ce que coûteraient $bits bits", "ما يكلّفه $bits بت"),
                    if (finishes) tr("runs", "tourne", "يعمل") else tr("never finishes", "ne finit jamais", "لا ينتهي")
                )
                KeyValue(tr("operations", "opérations", "العمليات"), humanCount(expected))
                KeyValue(tr("at this phone's rate", "à la vitesse de ce téléphone", "بسرعة هذا الهاتف"),
                    if (rate > 0) humanSeconds(seconds) else "—")
                if (q.optLong("table_bytes") > 0) {
                    KeyValue(tr("table", "table", "الجدول"), humanBytes(q.optLong("table_bytes")))
                }
                KeyValue(tr("rate used", "vitesse utilisée", "السرعة المستعملة"),
                    if (rate > 0) humanCount(rate) + " op/s" else tr("not measured yet", "pas encore mesurée", "غير مقيسة بعد"))
            }
            if (!finishes) {
                HonestyCard(
                    if (onK1)
                        tr("Why this never ends", "Pourquoi ceci ne finit jamais", "لماذا لا ينتهي هذا أبدًا")
                    else
                        tr("Why no toy curve runs at this size", "Pourquoi aucune courbe jouet ne tourne à cette taille", "لماذا لا يعمل أي منحنى صغير بهذا الحجم"),
                    if (onK1)
                        tr("Every hop here is a real group operation on secp256k1, and they are counted as they happen. What the walk cannot do is cover an interval this wide: the steps it needs grow faster than any phone's rate. The number above is the same formula for that size divided by the rate this phone reached, and dividing a number by a speed is not a measurement.",
                            "Chaque saut ici est une vraie opération de groupe sur secp256k1, et ils sont comptés au fur et à mesure. Ce que la marche ne peut pas faire, c'est couvrir un intervalle aussi large : les pas nécessaires croissent plus vite que la vitesse d'aucun téléphone. Le nombre ci-dessus est la même formule pour cette taille divisée par la vitesse atteinte par ce téléphone, et diviser un nombre par une vitesse n'est pas une mesure.",
                            "كل قفزة هنا عملية زمرية حقيقية على secp256k1، وتُعدّ لحظة وقوعها. وما لا تستطيعه المسيرة هو تغطية فترة بهذا الاتساع: الخطوات اللازمة تنمو أسرع من سرعة أي هاتف. والرقم أعلاه هو الصيغة نفسها لذلك الحجم مقسومة على السرعة التي بلغها هذا الهاتف، وقسمة رقم على سرعة ليست قياسًا.")
                    else
                        tr("The toy curves stop at ${Native.MAX_BITS} bits, because their order has to fit in a 64-bit integer. Pick secp256k1 above and the walk runs on the 256-bit curve itself at any size; it just does not end. The number above is the same formula divided by the rate this phone reached, and dividing a number by a speed is not a measurement.",
                            "Les courbes jouets s'arrêtent à ${Native.MAX_BITS} bits, car leur ordre doit tenir dans un entier de 64 bits. Choisissez secp256k1 ci-dessus et la marche tourne sur la courbe de 256 bits elle-même, à n'importe quelle taille ; simplement, elle ne se termine pas. Le nombre ci-dessus est la même formule divisée par la vitesse atteinte par ce téléphone, et diviser un nombre par une vitesse n'est pas une mesure.",
                            "تتوقّف المنحنيات الصغيرة عند ${Native.MAX_BITS} بت، لأن رتبتها يجب أن تسع في عدد صحيح من 64 بت. اختر secp256k1 أعلاه فتعمل المسيرة على منحنى الـ 256 بت نفسه عند أي حجم؛ غير أنها لا تنتهي. والرقم أعلاه هو الصيغة نفسها مقسومة على السرعة التي بلغها هذا الهاتف، وقسمة رقم على سرعة ليست قياسًا."),
                    Rose
                )
            }
            if (bits == Native.MAX_QUOTED_BITS) {
                HonestyCard(
                    tr("256 bits is what a real key is", "256 bits, c'est ce qu'est une vraie clé", "256 بت هو ما عليه المفتاح الحقيقي"),
                    tr("Every screen here works on the real 256-bit curve, this one included: pick secp256k1 above and the search walks the same group that holds real keys. What stops is the finding, not the arithmetic. A key drawn from a narrow interval is found on that curve in seconds, which is the point: what protects a key is that nobody can guess where it is, not the size of the curve it sits on.",
                        "Chaque écran ici travaille sur la vraie courbe de 256 bits, celui-ci compris : choisissez secp256k1 ci-dessus et la recherche parcourt le groupe même où vivent les vraies clés. Ce qui s'arrête, c'est de trouver, pas l'arithmétique. Une clé tirée d'un intervalle étroit est trouvée sur cette courbe en quelques secondes, et c'est tout le propos : ce qui protège une clé, c'est que personne ne sache où elle est, pas la taille de la courbe qui la porte.",
                        "كل شاشة هنا تعمل على منحنى الـ 256 بت الحقيقي، وهذه منها: اختر secp256k1 أعلاه فيجوب البحث الزمرة نفسها التي تحمل المفاتيح الحقيقية. ما يتوقّف هو العثور، لا الحساب. فمفتاح سُحب من فترة ضيّقة يُعثر عليه على ذلك المنحنى في ثوان، وهذا هو المقصد: ما يحمي المفتاح أن لا أحد يعرف أين هو، لا حجم المنحنى الذي يقوم عليه."),
                    Violet
                )
            }
        }

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(enabled = !running && canStart, onClick = {
                failure = null
                val k = (1L..1_000_000L).random()
                // On secp256k1 the core draws the key from a seed, so a run can
                // be repeated exactly; the seed and the key both come back.
                val seed = (1L..1_000_000L).random()
                val r = if (onK1)
                    Core.call(Native.OP_JOB_NEW, "kind=$kind|curve=k1|bits=$bits|seed=$seed")
                else
                    Core.call(Native.OP_JOB_NEW, "kind=$kind|bits=$bits|k=$k")
                runCatching {
                    val o = JSONObject(r)
                    if (!o.optBoolean("ok")) {
                        failure = o.optString("error")
                        job = -1
                    } else {
                        job = o.optInt("job", -1)
                        // The real curve's order does not fit in a Long: it
                        // travels as hex and stays out of the record's order.
                        order = if (onK1) 0L else o.optLong("order")
                        keyHex = o.optString("key", "")
                        expectedOps = o.optDouble("expected_ops", 0.0)
                        worstOps = o.optDouble("worst_ops", 0.0)
                        tableBytes = o.optLong("table_bytes")
                        equation = o.optString("equation")
                        ops = 0L; table = 0; found = null; foundHex = null; elapsed = 0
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
                        AttackService.start(context, job, kind, bits, model.effort.burst,
                            model.effort.sliceMs, curve = if (onK1) "secp256k1" else "toy")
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
                    ?: foundHex?.let { "0x" + it.trimStart('0').ifEmpty { "0" } }
                    ?: if (running) tr("searching", "recherche", "جارٍ البحث")
                    else if (job >= 0) tr("not found", "non trouvé", "لم يُوجد") else "—")
            // On the real curve the key the run is looking for is drawn from a
            // seed and shown from the start. Hiding it would suggest the search
            // is doing something it is not: it walks the group, it does not
            // read the key.
            if (onK1 && keyHex.isNotEmpty()) {
                KeyValue(tr("key it hid", "clé cachée", "المفتاح المخبّأ"),
                    "0x" + keyHex.trimStart('0').ifEmpty { "0" })
            }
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
