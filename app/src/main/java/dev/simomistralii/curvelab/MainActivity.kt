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

private val primary = listOf(
    Dest("Inspect", Icons.Filled.Search),
    Dest("Curve", Icons.Filled.ShowChart),
    Dest("Attacks", Icons.Filled.Bolt),
    Dest("Watch", Icons.Filled.Star),
    Dest("More", Icons.Filled.MoreHoriz),
)

private val secondary = listOf(
    "BIP-32" to Icons.Filled.AccountTree,
    "Selftest" to Icons.Filled.CheckCircle,
    "Timing" to Icons.Filled.Timer,
    "Measurements" to Icons.Filled.Memory,
    "History" to Icons.Filled.History,
    "The wall" to Icons.Filled.AlignVerticalBottom,
    "Race" to Icons.Filled.Speed,
)

@OptIn(ExperimentalMaterial3Api::class)
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val model = AppModel(this)
        setContent {
            CurveLabTheme(dark = true) {
                Surface(color = MaterialTheme.colorScheme.background, modifier = Modifier.fillMaxSize()) {
                    var tab by remember { mutableIntStateOf(0) }
                    var more by remember { mutableStateOf<String?>(null) }
                    var effortOpen by remember { mutableStateOf(false) }

                    Scaffold(
                        topBar = {
                            TopAppBar(
                                title = { Text(more ?: "Curve Lab", color = Paper) },
                                navigationIcon = {
                                    if (more != null) {
                                        IconButton(onClick = { more = null }) {
                                            Icon(Icons.Filled.ArrowBack, "Back", tint = Paper)
                                        }
                                    }
                                },
                                actions = {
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
                                primary.forEachIndexed { i, d ->
                                    NavigationBarItem(
                                        selected = tab == i && more == null,
                                        onClick = { tab = i; more = null },
                                        icon = { Icon(d.icon, d.label) },
                                        label = { Text(d.label) }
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
                                    "BIP-32" -> ExplorerScreen(model)
                                    "Selftest" -> SelftestScreen(model)
                                    "Timing" -> TimingScreen(model)
                                    "Measurements" -> MeasurementsScreen(model)
                                    "History" -> HistoryScreen(model)
                                    "The wall" -> WallScreen(model)
                                    "Race" -> RaceScreen(model)
                                    else -> MoreScreen(onOpen = { more = it })
                                }
                            }
                        }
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

@Composable
private fun MoreScreen(onOpen: (String) -> Unit) {
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text("More", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("Everything else in the lab.", style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant)
        secondary.forEach { (name, icon) ->
            Card(
                onClick = { onOpen(name) },
                colors = CardDefaults.cardColors(containerColor = Ink2),
                modifier = Modifier.fillMaxWidth()
            ) {
                Row(Modifier.padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
                    Icon(icon, null, tint = Mint)
                    Spacer(Modifier.width(14.dp))
                    Text(name, color = Paper, style = MaterialTheme.typography.titleMedium)
                    Spacer(Modifier.weight(1f))
                    Icon(Icons.Filled.ChevronRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}
