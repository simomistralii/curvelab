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

private val secondary = listOf(
    "bip32" to Icons.Filled.AccountTree,
    "selftest" to Icons.Filled.CheckCircle,
    "timing" to Icons.Filled.Timer,
    "measure" to Icons.Filled.Memory,
    "history" to Icons.Filled.History,
    "wall" to Icons.Filled.AlignVerticalBottom,
    "race" to Icons.Filled.Speed,
)

private fun secondaryLabel(key: String): String = when (key) {
    "bip32" -> "BIP-32"
    "selftest" -> "Selftest"
    "timing" -> "Timing"
    "measure" -> "Measurements"
    "history" -> "History"
    "wall" -> "The wall"
    else -> "Race"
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
                            title = { Text("Effort") },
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
                                                Text(e.label + "  ·  ${e.threads} threads", color = Paper)
                                                Text("up to ${e.maxBits} bits · ${e.timingSamples} timing samples",
                                                    style = MaterialTheme.typography.labelSmall, color = Mint)
                                                Text("heat: ${e.heat} · battery: ${e.battery} (unmeasured)",
                                                    style = MaterialTheme.typography.labelSmall,
                                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                                            }
                                        }
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    Text("Thread counts and caps are enforced by the core. Heat and battery are " +
                                        "not measured on this device; the Measurements screen is how that changes.",
                                        style = MaterialTheme.typography.labelSmall, color = Amber)
                                }
                            },
                            confirmButton = { TextButton(onClick = { effortOpen = false }) { Text("Done") } }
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
        secondary.forEach { (key, icon) ->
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
