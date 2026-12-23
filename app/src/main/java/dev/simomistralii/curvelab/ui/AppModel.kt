package dev.simomistralii.curvelab.ui

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.simomistralii.curvelab.data.AddressInfo
import dev.simomistralii.curvelab.data.Effort
import dev.simomistralii.curvelab.data.Store
import dev.simomistralii.curvelab.data.WatchEntry
import dev.simomistralii.curvelab.data.inspectJson
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native

class AppModel(context: Context) {
    val store = Store(context.applicationContext)
    val watchlist = mutableStateListOf<WatchEntry>()

    var effort by mutableStateOf(store.effort)
        private set
    var esploraEnabled by mutableStateOf(store.esploraEnabled)
        private set
    var esploraServer by mutableStateOf(store.esploraServer)
        private set
    var lastResult by mutableStateOf<AddressInfo?>(null)

    init { watchlist.addAll(store.load()) }

    fun chooseEffort(e: Effort) { effort = e; store.effort = e }
    fun toggleEsplora(on: Boolean) { esploraEnabled = on; store.esploraEnabled = on }
    fun chooseServer(s: String) { esploraServer = s; store.esploraServer = s }

    fun inspect(address: String): AddressInfo {
        val json = runCatching { Core.call(Native.OP_INSPECT, address.trim()) }
            .getOrElse { """{"ok":false,"error":"native core unavailable"}""" }
        val info = inspectJson(address.trim(), json)
        lastResult = info
        return info
    }

    fun addToWatchlist(info: AddressInfo, name: String) {
        if (watchlist.any { it.address == info.address }) return
        watchlist.add(WatchEntry(info.address, name.ifBlank { info.kind + " " + info.network }))
        persist()
    }

    fun rename(entry: WatchEntry, name: String) { entry.name = name; persist() }
    fun remove(entry: WatchEntry) { watchlist.remove(entry); persist() }
    fun persist() { store.save(watchlist) }
    fun importFrom(text: String) {
        runCatching { store.importText(text) }.getOrNull()?.forEach { e ->
            if (watchlist.none { it.address == e.address }) watchlist.add(e)
        }
        persist()
    }
    fun exportTo(): String = store.exportText(watchlist)
}
