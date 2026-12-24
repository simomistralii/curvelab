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
    // "toy" for the small curves, "secp256k1" for a run on the real one.
    val curve: String = "toy",
    // The key a secp256k1 run recovered. It does not fit in a Long, so the
    // 256-bit answer travels as hex beside `found`, which stays null there.
    val foundHex: String? = null,
) {
    val answered: Boolean get() = found != null || foundHex != null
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
                    curve = if (o.has("curve")) o.optString("curve") else "toy",
                    foundHex = if (o.has("foundHex") && !o.isNull("foundHex"))
                        o.getString("foundHex") else null,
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
                put("curve", r.curve)
                if (r.foundHex == null) put("foundHex", JSONObject.NULL) else put("foundHex", r.foundHex)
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
                put("curve", r.curve)
                if (r.foundHex == null) put("foundHex", JSONObject.NULL) else put("foundHex", r.foundHex)
                put("opsPerSecond", r.opsPerSec)
            })
        }
        return JSONObject().apply {
            put("app", "Curve Lab"); put("format", 1)
            put("note", "Measured on the device that produced them. A run on a toy curve searches the whole group; a run on secp256k1 searches the interval its key was drawn from, and only a narrow interval ever ends.")
            put("runs", arr)
        }.toString(2)
    }

    /**
     * The same runs as a spreadsheet.
     *
     * JSON was the only way out, which means the runs could be archived and not
     * plotted: a sheet or R reads a CSV and does not read this JSON without
     * work. The caveat rides on the first line as a comment so it cannot be
     * separated from the numbers, and every field is a plain value with no
     * comma in it, so no quoting is needed.
     */
    fun exportCsv(runs: List<RunRecord>): String {
        val sb = StringBuilder()
        sb.append("# Curve Lab measured runs. bits is the search space: the whole group ")
            .append("on a toy curve, the key's interval on secp256k1.\n")
        sb.append("at_unix_ms,curve,kind,bits,curve_order,ops,elapsed_ms,ops_per_second,found,table_size,effort,capped\n")
        runs.forEach { r ->
            sb.append(r.at).append(',')
                .append(r.curve).append(',')
                .append(r.kind).append(',')
                .append(r.bits).append(',')
                .append(r.order).append(',')
                .append(r.ops).append(',')
                .append(r.elapsedMs).append(',')
                .append(String.format(java.util.Locale.US, "%.1f", r.opsPerSec)).append(',')
                .append(r.found?.toString() ?: r.foundHex ?: "").append(',')
                .append(r.tableSize).append(',')
                .append(r.effort).append(',')
                .append(r.capped).append('\n')
        }
        return sb.toString()
    }
}
