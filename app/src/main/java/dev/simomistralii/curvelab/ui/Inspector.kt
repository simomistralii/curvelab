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
    val scroll = rememberScrollState()

    Column(
        Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp)
    ) {
        Text("Address inspector", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("Decoded locally. Nothing leaves the phone.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        OutlinedTextField(
            value = text,
            onValueChange = { text = it },
            label = { Text("Bitcoin address") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp)
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button(onClick = { result = model.inspect(text) }, enabled = text.isNotBlank()) { Text("Inspect") }
            OutlinedButton(onClick = {
                text = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4"
            }) { Text("Example") }
        }

        result?.let { info ->
            if (!info.ok) {
                HonestyCard("Not a valid address", info.error ?: "unknown error", Rose)
            } else {
                Panel {
                    SectionTitle(info.kind + " / " + info.network)
                    KeyValue("type", info.kind)
                    KeyValue("network", info.network)
                    KeyValue("payload", info.payload.take(24) + if (info.payload.length > 24) "..." else "")
                    Spacer(Modifier.height(8.dp))
                    Label("scriptPubKey")
                    Mono(info.script)
                }
                Panel {
                    SectionTitle("What can spend it")
                    info.spend.forEach { s ->
                        Row(Modifier.padding(vertical = 3.dp)) {
                            Text("•  ", color = Mint)
                            Text(s, style = MaterialTheme.typography.bodySmall, color = Paper)
                        }
                    }
                    info.notes.forEach { n ->
                        Spacer(Modifier.height(6.dp))
                        Label(n)
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    OutlinedTextField(
                        value = name, onValueChange = { name = it },
                        label = { Text("Name it (optional)") }, singleLine = true,
                        modifier = Modifier.weight(1f), shape = RoundedCornerShape(14.dp)
                    )
                    Spacer(Modifier.width(8.dp))
                    Button(onClick = { model.addToWatchlist(info, name); name = "" }) { Text("Watch") }
                }
            }
        }

        HonestyCard(
            "Scanning is not wired in this build",
            "Paste works; camera scanning needs a QR decoder that is not part of this build yet. " +
                "The address is decoded on the device, so the inspector works with the network off."
        )
    }
}
