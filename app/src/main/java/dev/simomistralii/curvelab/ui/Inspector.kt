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

        result?.takeIf { it.ok }?.let { info -> QuantumPanel(info) }

        HonestyCard(
            "Scanning is not wired in this build",
            "Paste works; camera scanning needs a QR decoder that is not part of this build yet. " +
                "The address is decoded on the device, so the inspector works with the network off."
        )
    }
}


@Composable
private fun QuantumPanel(info: AddressInfo) {
    val keyBased = info.kind == "P2PKH" || info.kind == "P2WPKH" || info.kind == "P2TR"
    Panel(accent = Violet) {
        SectionTitle("Under a quantum adversary")
        Text(
            if (keyBased)
                "This address commits to a public key. Once that key is on chain, an adversary with a " +
                    "large enough fault-tolerant quantum computer could run Shor's algorithm against it " +
                    "and derive the private key. Until the key is revealed, the hash is the only thing " +
                    "standing in the way."
            else
                "This address commits to a script hash, not a key. What a quantum adversary could do " +
                    "depends entirely on the script, which the address does not reveal; this app will not " +
                    "guess at it.",
            style = MaterialTheme.typography.bodySmall, color = Paper
        )
        Spacer(Modifier.height(10.dp))
        Label("What the proposed output type changes")
        Text(
            "Note 000011 of Anthropic's crypto-notes examines a design by Antoine Poinsot and nine " +
                "collaborators: an output that is a Merkle root over leaves, with an everyday ECC leaf " +
                "and a permanent post-quantum leaf using SHRINCS, a hash-based scheme built on SHA-256. " +
                "A later soft fork could then disable the ECC leaves without confiscating anything, " +
                "because every owner keeps the backup leaf. A stateless SHRINCS signature costs 5,777 " +
                "bytes, which is why the same note puts a block at roughly 300 payments through backups " +
                "against 4,700 Taproot payments today.",
            style = MaterialTheme.typography.bodySmall, color = Paper
        )
        Spacer(Modifier.height(10.dp))
        Label("Assumptions, stated rather than hidden")
        Text(
            "1. That a cryptographically relevant quantum computer exists. None is known to. " +
                "2. That the design above is a proposal, not consensus; nothing on chain uses it yet. " +
                "3. That the numbers quoted are the note's, not measurements of ours. " +
                "This app gives no timeline and no confidence figure, because it cannot support one.",
            style = MaterialTheme.typography.bodySmall, color = Paper.copy(alpha = 0.85f)
        )
        Spacer(Modifier.height(6.dp))
        Mono("source: crypto-notes note 000011 (github.com/anthropics/crypto-notes)", 10,
            MaterialTheme.colorScheme.onSurfaceVariant)
    }
}
