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
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.data.Effort
import dev.simomistralii.curvelab.ui.*

private data class Dest(val label: String, val icon: androidx.compose.ui.graphics.vector.ImageVector)

private val dests = listOf(
    Dest("Inspect", Icons.Filled.Search),
    Dest("Curve", Icons.Filled.ShowChart),
    Dest("Attacks", Icons.Filled.Bolt),
    Dest("Watch", Icons.Filled.Star),
    Dest("Selftest", Icons.Filled.CheckCircle),
    Dest("Timing", Icons.Filled.Timer),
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
                    var effortOpen by remember { mutableStateOf(false) }

                    Scaffold(
                        topBar = {
                            TopAppBar(
                                title = { Text("Curve Lab", color = Paper) },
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
                                dests.forEachIndexed { i, d ->
                                    NavigationBarItem(
                                        selected = tab == i,
                                        onClick = { tab = i },
                                        icon = { Icon(d.icon, d.label) },
                                        label = { Text(d.label) }
                                    )
                                }
                            }
                        }
                    ) { pad ->
                        Box(Modifier.padding(pad)) {
                            AnimatedContent(
                                targetState = tab,
                                transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(140)) },
                                label = "screen"
                            ) { t ->
                                when (t) {
                                    0 -> InspectorScreen(model)
                                    1 -> VisualiserScreen(model)
                                    2 -> AttacksScreen(model)
                                    3 -> WatchlistScreen(model)
                                    4 -> SelftestScreen(model)
                                    else -> TimingScreen(model)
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
                                                Text("heat: ${e.heat} · battery: ${e.battery}",
                                                    style = MaterialTheme.typography.labelSmall,
                                                    color = MaterialTheme.colorScheme.onSurfaceVariant)
                                            }
                                        }
                                    }
                                    Spacer(Modifier.height(8.dp))
                                    Text("Thread counts and caps are enforced by the core. Heat and battery figures are " +
                                        "not measured on this device yet.", style = MaterialTheme.typography.labelSmall,
                                        color = Amber)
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
