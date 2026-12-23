package dev.simomistralii.curvelab.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native
import org.json.JSONObject

private data class Child(val index: Int, val address: String, val error: String?)

@Composable
fun ExplorerScreen(model: AppModel) {
    var key by remember { mutableStateOf("") }
    var path by remember { mutableStateOf("0") }
    var error by remember { mutableStateOf<String?>(null) }
    var info by remember { mutableStateOf<JSONObject?>(null) }
    var children by remember { mutableStateOf(emptyList<Child>()) }
    val scroll = rememberScrollState()

    fun derive() {
        val r = Core.call(Native.OP_XPUB_DERIVE, "key=${key.trim()}|path=${path.trim()}|count=6")
        val o = JSONObject(r)
        if (!o.optBoolean("ok")) { error = o.optString("error"); return }
        info = o
        val arr = o.optJSONArray("children") ?: return
        children = (0 until arr.length()).map { i ->
            val c = arr.getJSONObject(i)
            Child(c.optInt("index"), c.optString("p2wpkh"), if (c.has("error")) c.getString("error") else null)
        }
    }

    fun load() {
        error = null; info = null; children = emptyList()
        val r = Core.call(Native.OP_XPUB_PARSE, "key=${key.trim()}")
        val o = JSONObject(r)
        if (!o.optBoolean("ok")) { error = o.optString("error"); return }
        info = o
        derive()
    }

    Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text("BIP-32 explorer", style = MaterialTheme.typography.headlineSmall, color = Paper)
        Text("Public keys only. Paste an xpub and walk the tree downward.",
            style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)

        OutlinedTextField(value = key, onValueChange = { key = it },
            label = { Text("Extended public key (xpub / tpub)") }, modifier = Modifier.fillMaxWidth(),
            shape = RoundedCornerShape(14.dp))

        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(value = path, onValueChange = { path = it },
                label = { Text("Path (e.g. 0/1/2)") }, singleLine = true,
                modifier = Modifier.weight(1f), shape = RoundedCornerShape(14.dp))
            Button(onClick = { if (key.isBlank()) error = "Paste an xpub first." else load() }) { Text("Load") }
        }

        error?.let { HonestyCard("Cannot use that key", it, Rose) }

        info?.let { o ->
            Panel {
                SectionTitle(o.optString("network").ifBlank { "extended key" }, "depth ${o.optInt("depth")}")
                KeyValue("fingerprint", o.optString("fingerprint", "-"))
                KeyValue("pubkey", o.optString("pubkey").take(24) + "...")
                Spacer(Modifier.height(6.dp))
                Label("addresses for this key")
                Mono(o.optString("p2wpkh"), 11)
                Mono(o.optString("p2pkh"), 11)
                Mono(o.optString("p2tr"), 11)
            }
        }

        if (children.isNotEmpty()) {
            Panel(accent = Violet) {
                SectionTitle("Children of /$path", "${children.size} shown")
                children.forEach { c ->
                    if (c.error != null) {
                        Mono("${c.index}: ${c.error}", 11, Amber)
                    } else {
                        Mono("${c.index}: ${c.address}", 11, Paper)
                    }
                }
            }
        }

        HonestyCard(
            "Why a private key is refused",
            "Paste an xprv and the app stops and says why: a private key on a phone, in a lab app, " +
                "is exactly the habit this app argues against. Hardened steps are refused for the same " +
                "reason, because they cannot be computed from a public key at all."
        )
    }
}
