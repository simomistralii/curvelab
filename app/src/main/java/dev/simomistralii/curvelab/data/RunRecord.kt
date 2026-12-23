package dev.simomistralii.curvelab.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * One measured run. Stored so results can be compared later instead of
 * remembered, and so every number on the history and wall screens is one the
 * app actually measured.
 */
data class RunRecord(
    val id: String,
    val at: Long,
    val kind: String,
    val bits: Int,
    val order: Long,
    val ops: Long,
    val elapsedMs: Long,
    val found: Long?,
    val tableSize: Int,
    val effort: String,
    val capped: Boolean,
) {
    val answered: Boolean get() = found != null
    val opsPerSec: Double get() = if (elapsedMs <= 0) 0.0 else ops * 1000.0 / elapsedMs
}

class RunHistory(context: Context) {
    private val file = File(context.filesDir, "runs.json")

    fun load(): List<RunRecord> {
        val f: File = file
        if (!f.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(f.readText())
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                RunRecord(
                    id = o.getString("id"),
                    at = o.getLong("at"),
                    kind = o.getString("kind"),
                    bits = o.optInt("bits"),
                    order = o.optLong("order"),
                    ops = o.optLong("ops"),
                    elapsedMs = o.optLong("elapsedMs"),
                    found = if (o.has("found") && !o.isNull("found")) o.getLong("found") else null,
                    tableSize = o.optInt("tableSize"),
                    effort = o.optString("effort"),
                    capped = o.optBoolean("capped"),
                )
            }
        }.getOrDefault(emptyList())
    }

    fun save(runs: List<RunRecord>) {
        val arr = JSONArray()
        runs.forEach { r ->
            arr.put(JSONObject().apply {
                put("id", r.id); put("at", r.at); put("kind", r.kind); put("bits", r.bits)
                put("order", r.order); put("ops", r.ops); put("elapsedMs", r.elapsedMs)
                if (r.found == null) put("found", JSONObject.NULL) else put("found", r.found)
                put("tableSize", r.tableSize); put("effort", r.effort); put("capped", r.capped)
            })
        }
        file.writeText(arr.toString(2))
    }

    fun exportText(runs: List<RunRecord>): String {
        val arr = JSONArray()
        runs.forEach { r ->
            arr.put(JSONObject().apply {
                put("id", r.id); put("at", r.at); put("kind", r.kind); put("bits", r.bits)
                put("curveOrder", r.order); put("ops", r.ops); put("elapsedMs", r.elapsedMs)
                if (r.found == null) put("found", JSONObject.NULL) else put("found", r.found)
                put("tableSize", r.tableSize); put("effort", r.effort); put("capped", r.capped)
                put("opsPerSecond", r.opsPerSec)
            })
        }
        return JSONObject().apply {
            put("app", "Curve Lab"); put("format", 1)
            put("note", "Measured on the device that produced them. Toy curves only; nothing here says anything about 256-bit keys.")
            put("runs", arr)
        }.toString(2)
    }
}
