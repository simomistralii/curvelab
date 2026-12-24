package dev.simomistralii.curvelab.ui

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import dev.simomistralii.curvelab.data.AddressInfo
import dev.simomistralii.curvelab.data.Effort
import dev.simomistralii.curvelab.data.Measurement
import dev.simomistralii.curvelab.data.MeasurementStore
import dev.simomistralii.curvelab.data.RunHistory
import dev.simomistralii.curvelab.data.RunRecord
import dev.simomistralii.curvelab.data.Store
import dev.simomistralii.curvelab.data.WatchEntry
import dev.simomistralii.curvelab.data.inspectJson
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.core.Native

class AppModel(context: Context) {
    val store = Store(context.applicationContext)
    val watchlist = mutableStateListOf<WatchEntry>()
    val runs = mutableStateListOf<RunRecord>()
    private val history = RunHistory(context.applicationContext)
    private val measurementStore = MeasurementStore(context.applicationContext)
    val measurementList = mutableStateListOf<Measurement>()

    var darkTheme by mutableStateOf(store.darkTheme)
        private set
    var lang by mutableStateOf(Lang.entries.firstOrNull { it.code == store.lang } ?: Lang.EN)
        private set
    var effort by mutableStateOf(store.effort)
        private set
    var esploraEnabled by mutableStateOf(store.esploraEnabled)
        private set
    var esploraServer by mutableStateOf(store.esploraServer)
        private set
    var allowCleartext by mutableStateOf(store.allowCleartext)
        private set
    var lastResult by mutableStateOf<AddressInfo?>(null)

    /** The last group-operation rate a finished run measured, for the estimates. */
    var measuredOpsPerSecond by mutableStateOf(0.0)
        private set

    init {
        watchlist.addAll(store.load())
        runs.addAll(history.load())
        measurementList.addAll(measurementStore.load())
        measuredOpsPerSecond = runs.firstOrNull { it.elapsedMs > 0 && it.ops > 0 }
            ?.let { it.ops * 1000.0 / it.elapsedMs } ?: 0.0
    }

    fun toggleTheme() { darkTheme = !darkTheme; store.darkTheme = darkTheme }

    fun chooseLang(l: Lang) { lang = l; store.lang = l.code }

    fun chooseEffort(e: Effort) { effort = e; store.effort = e }
    fun toggleEsplora(on: Boolean) { esploraEnabled = on; store.esploraEnabled = on }
    fun chooseServer(s: String) { esploraServer = s; store.esploraServer = s }
    fun toggleCleartext(on: Boolean) { allowCleartext = on; store.allowCleartext = on }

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

    fun addRun(
        kind: String, bits: Int, order: Long, ops: Long, ms: Long, found: Long?,
        effort: String, capped: Boolean,
        curve: String = "toy", foundHex: String? = null,
    ) {
        val r = RunRecord(
            id = "run-${System.currentTimeMillis()}-${runs.size}",
            at = System.currentTimeMillis(), kind = kind, bits = bits, order = order,
            ops = ops, elapsedMs = ms, found = found, tableSize = 0, effort = effort, capped = capped,
            curve = curve, foundHex = foundHex,
        )
        runs.add(0, r)
        history.save(runs)
        // Estimates elsewhere are in seconds, which needs a rate measured on this
        // phone rather than a number written into the app on another machine.
        if (ms > 0 && ops > 0) measuredOpsPerSecond = ops * 1000.0 / ms
    }

    val measurements: List<Measurement> get() = measurementList

    fun addMeasurement(m: Measurement) {
        measurementList.add(0, m)
        measurementStore.save(measurementList)
    }

    fun exportMeasurements(): String = measurementStore.exportText(measurementList)

    fun measuredFor(effort: String): Measurement? = measurementList.firstOrNull { it.effort == effort }

    fun clearRuns() { runs.clear(); history.save(runs) }
    fun exportRuns(): String = history.exportText(runs)

    fun exportRunsCsv(): String = history.exportCsv(runs)
}
