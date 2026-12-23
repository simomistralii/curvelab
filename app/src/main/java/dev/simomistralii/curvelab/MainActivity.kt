package dev.simomistralii.curvelab

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.data.Effort
import dev.simomistralii.curvelab.ui.*

private data class Dest(val label: String, val icon: ImageVector)

private val primaryIcons = listOf(
    Icons.Filled.Search,
    Icons.Filled.ShowChart,
    Icons.Filled.Bolt,
    Icons.Filled.Star,
    Icons.Filled.MoreHoriz,
)

/**
 * The More menu. It was one flat list, and with the lab tools added it would be
 * fourteen cards in a row with no order to them. The groups are the three
 * things the app actually does: read a key, do the arithmetic, measure it.
 */
private val groups: List<Pair<Int, List<Pair<String, ImageVector>>>> = listOf(
    0 to listOf(
        "bip32" to Icons.Filled.AccountTree,
        "scan" to Icons.Filled.FormatListNumbered,
        "point" to Icons.Filled.Adjust,
        "codec" to Icons.Filled.Translate,
        "script" to Icons.Filled.Code,
    ),
    1 to listOf(
        "hash" to Icons.Filled.Tag,
        "schnorr" to Icons.Filled.Draw,
        "taproot" to Icons.Filled.Park,
        "wall" to Icons.Filled.AlignVerticalBottom,
    ),
    2 to listOf(
        "selftest" to Icons.Filled.CheckCircle,
        "timing" to Icons.Filled.Timer,
        "measure" to Icons.Filled.Memory,
        "race" to Icons.Filled.Speed,
        "history" to Icons.Filled.History,
    ),
)

@Composable
private fun groupLabel(i: Int): String = when (i) {
    0 -> tr("Keys and addresses", "Clés et adresses", "المفاتيح والعناوين")
    1 -> tr("The arithmetic", "L'arithmétique", "الحساب")
    else -> tr("Measurement", "Mesure", "القياس")
}

/**
 * The names in the More menu and the title bar. These were English whatever the
 * language was set to, which made the menu the one place in the app that did not
 * follow the Arabic or French switch.
 */
@Composable
private fun secondaryLabel(key: String): String = when (key) {
    "bip32" -> "BIP-32"
    "selftest" -> tr("Selftest", "Autotest", "الاختبار الذاتي")
    "timing" -> tr("Timing", "Chronométrage", "القياس الزمني")
    "measure" -> tr("Measurements", "Mesures", "القياسات")
    "history" -> tr("History", "Historique", "السجل")
    "wall" -> tr("The wall", "Le mur", "الجدار")
    "race" -> tr("Race", "Course", "سباق")
    "hash" -> tr("Hashes", "Empreintes", "البصمات")
    "codec" -> tr("Codecs", "Codages", "الترميزات")
    "point" -> tr("Public keys", "Clés publiques", "المفاتيح العامة")
    "schnorr" -> tr("Schnorr", "Schnorr", "شنور")
    "taproot" -> tr("Taproot", "Taproot", "تابروت")
    "script" -> tr("Script decoder", "Décodeur de script", "مفكّك السكربت")
    "scan" -> tr("Address scan", "Balayage d'adresses", "مسح العناوين")
    else -> key
}

@OptIn(ExperimentalMaterial3Api::class)
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val model = AppModel(this)
        setContent {
            DirectionalContent(model.lang) {
            CurveLabTheme(dark = model.darkTheme) {
                Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
                    var tab by remember { mutableIntStateOf(0) }
                    var more by remember { mutableStateOf<String?>(null) }
                    var effortOpen by remember { mutableStateOf(false) }
                    var langOpen by remember { mutableStateOf(false) }

                    Scaffold(
                        topBar = {
                            TopAppBar(
                                title = {
                                    Text(
                                        more?.let { secondaryLabel(it) }
                                            ?: tr("Curve Lab", "Curve Lab", "مختبر المنحنيات"),
                                        color = Paper
                                    )
                                },
                                navigationIcon = {
                                    if (more != null) {
                                        IconButton(onClick = { more = null }) {
                                            Icon(Icons.Filled.ArrowBack, "Back", tint = Paper)
                                        }
                                    }
                                },
                                actions = {
                                    AssistChip(
                                        onClick = { langOpen = true },
                                        label = { Text(model.lang.code.uppercase()) },
                                        leadingIcon = { Icon(Icons.Filled.Language, null, tint = Violet) }
                                    )
                                    Spacer(Modifier.width(6.dp))
                                    AssistChip(
                                        onClick = { effortOpen = true },
                                        label = { Text(model.effort.label) },
                                        leadingIcon = { Icon(Icons.Filled.Speed, null, tint = Mint) }
                                    )
                                    Spacer(Modifier.width(8.dp))
                                },
                                colors = TopAppBarDefaults.topAppBarColors(containerColor = Ink)
                            )
                        },
                        bottomBar = {
                            NavigationBar(containerColor = Ink2) {
                                val labels = listOf(
                                    tr("Inspect", "Inspecter", "فحص"),
                                    tr("Curve", "Courbe", "المنحنى"),
                                    tr("Attacks", "Attaques", "الهجمات"),
                                    tr("Watch", "Suivi", "المراقبة"),
                                    tr("More", "Plus", "المزيد"),
                                )
                                primaryIcons.forEachIndexed { i, icon ->
                                    NavigationBarItem(
                                        selected = tab == i && more == null,
                                        onClick = { tab = i; more = null },
                                        icon = { Icon(icon, labels[i]) },
                                        label = { Text(labels[i]) }
                                    )
                                }
                            }
                        }
                    ) { pad ->
                        Box(Modifier.padding(pad)) {
                            AnimatedContent(
                                targetState = more ?: tab.toString(),
                                transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(140)) },
                                label = "screen"
                            ) { key ->
                                when (key) {
                                    "0" -> InspectorScreen(model)
                                    "1" -> VisualiserScreen(model)
                                    "2" -> AttacksScreen(model)
                                    "3" -> WatchlistScreen(model)
                                    "bip32" -> ExplorerScreen(model)
                                    "selftest" -> SelftestScreen(model)
                                    "timing" -> TimingScreen(model)
                                    "measure" -> MeasurementsScreen(model)
                                    "history" -> HistoryScreen(model)
                                    "wall" -> WallScreen(model)
                                    "race" -> RaceScreen(model)
                                    "hash" -> HashScreen(model)
                                    "codec" -> CodecScreen(model)
                                    "point" -> PointScreen(model)
                                    "schnorr" -> SchnorrScreen(model)
                                    "taproot" -> TaprootScreen(model)
                                    "script" -> ScriptScreen(model)
                                    "scan" -> XpubScanScreen(model)
                                    else -> MoreScreen(onOpen = { more = it }, darkTheme = model.darkTheme, onToggleTheme = { model.toggleTheme() })
                                }
                            }
                        }
                    }

                    if (langOpen) {
                        AlertDialog(
                            onDismissRequest = { langOpen = false },
                            title = { Text(tr("Language", "Langue", "اللغة")) },
                            text = {
                                Column {
                                    Lang.entries.forEach { l ->
                                        Card(
                                            onClick = { model.chooseLang(l); langOpen = false },
                                            colors = CardDefaults.cardColors(
                                                containerColor = if (model.lang == l) Mint.copy(alpha = 0.16f) else Ink2
                                            ),
                                            modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)
                                        ) {
                                            Text(l.label, color = Paper, modifier = Modifier.padding(14.dp))
                                        }
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    Text(tr("Arabic switches the whole interface to right-to-left. Addresses and hex stay left-to-right.",
                                            "L'arabe bascule toute l'interface en droite à gauche. Les adresses et l'hexadécimal restent de gauche à droite.",
                                            "العربية تحوّل الواجهة كلها إلى الاتجاه من اليمين إلى اليسار، وتبقى العناوين والأرقام السداسية عشرية من اليسار إلى اليمين."),
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant)
                                }
                            },
                            confirmButton = { TextButton(onClick = { langOpen = false }) { Text("OK") } }
                        )
                    }

                    if (effortOpen) {
                        AlertDialog(
                            onDismissRequest = { effortOpen = false },
                            title = { Text(tr("Effort", "Effort", "الجهد")) },
                            text = {
                                Column {
                                    Effort.entries.forEach { e ->
                                        val selected = model.effort == e
                                        Card(
                                            onClick = { model.chooseEffort(e) },
                                            colors = CardDefaults.cardColors(
                                                containerColor = if (selected) Mint.copy(alpha = 0.16f) else Ink2
                                            ),
                                            modifier = Modifier.fillMaxWidth().padding(vertical = 3.dp)
                                        ) {
                                            Column(Modifier.padding(12.dp)) {
                                                Text(e.label, color = Paper)
                                                Text(tr("up to ${e.maxBits} bits · ${e.timingSamples} timing samples",
                                                        "jusqu'à ${e.maxBits} bits · ${e.timingSamples} échantillons",
                                                        "حتى ${e.maxBits} بت · ${e.timingSamples} عيّنة"),
                                                    style = MaterialTheme.typography.labelSmall, color = Mint)
                                                Text(tr("${e.burst} operations per call, ${e.sliceMs} ms at a time",
                                                        "${e.burst} opérations par appel, ${e.sliceMs} ms d'affilée",
                                                        "${e.burst} عملية لكل نداء، ${e.sliceMs} مللي ثانية في المرة"),
                                                    style = MaterialTheme.typography.labelSmall,
                                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                                            }
                                        }
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    Text(tr("The caps are enforced by the core, not here. One job runs on one " +
                                            "thread; these numbers are how much work it is given at a time. Heat and " +
                                            "battery are not measured on this device.",
                                        "Les plafonds sont appliqués par le cœur, pas ici. Un travail tourne sur un " +
                                            "seul fil ; ces nombres disent la quantité de travail donnée à la fois. " +
                                            "La chaleur et la batterie ne sont pas mesurées sur cet appareil.",
                                        "الحدود يفرضها النواة لا هذه الشاشة. وتعمل المهمة على خيط واحد؛ وهذه الأرقام " +
                                            "تقول كم من العمل يُعطى في المرة. والحرارة والبطارية غير مقيستين على هذا الجهاز."),
                                        style = MaterialTheme.typography.labelSmall, color = Amber)
                                }
                            },
                            confirmButton = { TextButton(onClick = { effortOpen = false }) { Text(tr("Done", "Terminé", "تم")) } }
                        )
                    }
                }
            }
        }
            }
    }
}

@Composable
private fun MoreScreen(onOpen: (String) -> Unit, darkTheme: Boolean, onToggleTheme: () -> Unit) {
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(tr("More", "Plus", "المزيد"), style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text(tr("Everything else in the lab.", "Tout le reste du laboratoire.", "وكل ما تبقّى في المختبر."),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
        Card(
            onClick = { onToggleTheme() },
            colors = CardDefaults.cardColors(containerColor = panelColor()),
            modifier = Modifier.fillMaxWidth()
        ) {
            Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(if (darkTheme) Icons.Filled.LightMode else Icons.Filled.DarkMode, null, tint = Mint)
                Spacer(Modifier.width(14.dp))
                Text(
                    if (darkTheme) tr("Light theme", "Thème clair", "المظهر الفاتح")
                    else tr("Dark theme", "Thème sombre", "المظهر الداكن"),
                    color = Paper, style = MaterialTheme.typography.titleMedium
                )
            }
        }
        groups.forEach { (index, entries) ->
            Spacer(Modifier.height(6.dp))
            Text(groupLabel(index), style = MaterialTheme.typography.labelLarge, color = Mint)
            entries.forEach { (key, icon) ->
                Card(
                    onClick = { onOpen(key) },
                    colors = CardDefaults.cardColors(containerColor = Ink2),
                    modifier = Modifier.fillMaxWidth()
                ) {
                    Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                        Icon(icon, null, tint = Mint)
                        Spacer(Modifier.width(14.dp))
                        Text(secondaryLabel(key), color = Paper, style = MaterialTheme.typography.titleMedium)
                        Spacer(Modifier.weight(1f))
                        Icon(Icons.Filled.ChevronRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        }
    }
}
