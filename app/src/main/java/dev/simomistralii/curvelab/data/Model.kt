package dev.simomistralii.curvelab.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

data class AddressInfo(
    val address: String,
    val kind: String,
    val network: String,
    val payload: String,
    val script: String,
    val spend: List<String>,
    val notes: List<String>,
    val error: String? = null,
) {
    val ok: Boolean get() = error == null
}

fun inspectJson(address: String, json: String): AddressInfo {
    val o = JSONObject(json)
    if (!o.optBoolean("ok")) {
        return AddressInfo(address, "", "", "", "", emptyList(), emptyList(),
            o.optString("error", "could not read this address"))
    }
    fun arr(k: String): List<String> {
        val a = o.optJSONArray(k) ?: return emptyList()
        return (0 until a.length()).map { a.getString(it) }
    }
    return AddressInfo(
        address = address,
        kind = o.optString("kind"),
        network = o.optString("network"),
        payload = o.optString("payload"),
        script = o.optString("script"),
        spend = arr("spend"),
        notes = arr("notes"),
    )
}

data class WatchEntry(
    val address: String,
    var name: String,
    val balanceSats: Long? = null,
    val txCount: Int? = null,
    val checkedAt: Long? = null,
)

/**
 * How hard a run is allowed to work.
 *
 * [burst] is the work handed to the core in one call, and [sliceMs] is how long
 * one call may keep going before it returns to the UI. It was called `threads`
 * in 0.2.0, which it never was: a job runs on one thread and this number only
 * scaled the batch. Calling it what it is keeps the Effort dialog honest.
 *
 * [maxBits] is the largest interval a search FINISHES in at this level. It is
 * not a ceiling on what will start: a search on secp256k1 runs at any size, it
 * just does not end past this. The top of the ladder is the toy curves' own
 * limit of 63 bits, and the levels below it are the sizes that finish in
 * seconds, in a few minutes, and overnight on a phone-class core at roughly a
 * million group operations a second.
 */
enum class Effort(
    val label: String,
    val burst: Int,
    val sliceMs: Int,
    val maxBits: Int,
    val timingSamples: Int,
    val heat: String,
    val battery: String,
) {
    NORMAL("Normal", 64, 8, 32, 2_000, "no sustained heat", "negligible"),
    MEDIUM("Medium", 512, 16, 44, 6_000, "warm on a long run", "small"),
    MAX("Max", 4_096, 24, 52, 20_000, "noticeably warm", "moderate"),
    ULTRA("Ultra", 32_768, 40, 63, 60_000, "sustained heat, may throttle", "high"),
}

class Store(context: Context) {
    private val file = File(context.filesDir, "watchlist.json")
    private val prefs = context.getSharedPreferences("curvelab", Context.MODE_PRIVATE)

    var effort: Effort
        get() {
            val stored = prefs.getString("effort", Effort.NORMAL.name)
            return Effort.entries.firstOrNull { it.name == stored } ?: Effort.NORMAL
        }
        set(v) { prefs.edit().putString("effort", v.name).apply() }

    var darkTheme: Boolean
        get() = prefs.getBoolean("dark", true)
        set(v) { prefs.edit().putBoolean("dark", v).apply() }

    /**
     * The interface language.
     *
     * It was hard-coded to English until someone opened the dialog and changed
     * it, so a phone set to French or Arabic still started in English and the
     * app looked like it had no translations at all. With nothing stored, the
     * device's own language decides, and only the three the app is written in
     * are offered.
     */
    var lang: String
        get() = prefs.getString("lang", null) ?: deviceLang()
        set(v) { prefs.edit().putString("lang", v).apply() }

    private fun deviceLang(): String {
        val tag = java.util.Locale.getDefault().language.lowercase(java.util.Locale.ROOT)
        return if (tag == "fr" || tag == "ar") tag else "en"
    }

    var esploraEnabled: Boolean
        get() = prefs.getBoolean("esplora", false)
        set(v) { prefs.edit().putBoolean("esplora", v).apply() }

    var esploraServer: String
        get() = prefs.getString("esplora_server", "https://blockstream.info/api")!!
        set(v) { prefs.edit().putString("esplora_server", v).apply() }

    /**
     * Off by default, and the only thing that lets the lookup use a plain http
     * server. A node on a home network is usually reachable over http only, so
     * without this the "point it at your own node" setting was decoration: the
     * request failed and the row simply never updated.
     */
    var allowCleartext: Boolean
        get() = prefs.getBoolean("allow_cleartext", false)
        set(v) { prefs.edit().putBoolean("allow_cleartext", v).apply() }

    fun load(): MutableList<WatchEntry> {
        val f: File = file
        if (!f.exists()) return mutableListOf()
        return runCatching {
            val arr = JSONArray(f.readText())
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                WatchEntry(
                    address = o.getString("address"),
                    name = o.optString("name", ""),
                    balanceSats = if (o.has("balanceSats") && !o.isNull("balanceSats")) o.getLong("balanceSats") else null,
                    txCount = if (o.has("txCount") && !o.isNull("txCount")) o.getInt("txCount") else null,
                    checkedAt = if (o.has("checkedAt") && !o.isNull("checkedAt")) o.getLong("checkedAt") else null,
                )
            }.toMutableList()
        }.getOrDefault(mutableListOf())
    }

    fun save(entries: List<WatchEntry>) {
        val arr = JSONArray()
        entries.forEach { e ->
            arr.put(JSONObject().apply {
                put("address", e.address)
                put("name", e.name)
                e.balanceSats?.let { put("balanceSats", it) }
                e.txCount?.let { put("txCount", it) }
                e.checkedAt?.let { put("checkedAt", it) }
            })
        }
        file.writeText(arr.toString(2))
    }

    fun exportText(entries: List<WatchEntry>): String {
        val arr = JSONArray()
        entries.forEach { e -> arr.put(JSONObject().apply { put("address", e.address); put("name", e.name) }) }
        return JSONObject().apply {
            put("app", "Curve Lab")
            put("format", 1)
            put("entries", arr)
        }.toString(2)
    }

    fun importText(text: String): List<WatchEntry> {
        val root = JSONObject(text)
        val arr = root.optJSONArray("entries") ?: JSONArray(text)
        return (0 until arr.length()).map { i ->
            val o = arr.getJSONObject(i)
            WatchEntry(o.getString("address"), o.optString("name", ""))
        }
    }
}
