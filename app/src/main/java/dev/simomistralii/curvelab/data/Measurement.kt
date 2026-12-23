package dev.simomistralii.curvelab.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/** One bounded measurement run. Every field is something the device reported. */
data class Measurement(
    val id: String,
    val at: Long,
    val durationMs: Long,
    val effort: String,
    val pssKb: Long,
    val frameAvgMs: Double,
    val frameP90Ms: Double,
    val frames: Int,
    val chargeDeltaUah: Long,
    val levelStart: Int,
    val levelEnd: Int,
    val ops: Long,
    val device: String,
) {
    /** mAh per hour implied by the charge counter over the run. */
    val drainMahPerHour: Double =
        if (durationMs <= 0) 0.0 else (chargeDeltaUah / 1000.0) * (3_600_000.0 / durationMs)
}

class MeasurementStore(context: Context) {
    private val file = File(context.filesDir, "measurements.json")

    fun load(): List<Measurement> {
        val f: File = file
        if (!f.exists()) return emptyList()
        return runCatching {
            val arr = JSONArray(f.readText())
            (0 until arr.length()).map { i ->
                val o = arr.getJSONObject(i)
                Measurement(
                    o.getString("id"), o.getLong("at"), o.getLong("durationMs"), o.getString("effort"),
                    o.optLong("pssKb"), o.optDouble("frameAvgMs"), o.optDouble("frameP90Ms"),
                    o.optInt("frames"), o.optLong("chargeDeltaUah"), o.optInt("levelStart"),
                    o.optInt("levelEnd"), o.optLong("ops"), o.optString("device"),
                )
            }
        }.getOrDefault(emptyList())
    }

    fun save(list: List<Measurement>) {
        val arr = JSONArray()
        list.forEach { m ->
            arr.put(JSONObject().apply {
                put("id", m.id); put("at", m.at); put("durationMs", m.durationMs); put("effort", m.effort)
                put("pssKb", m.pssKb); put("frameAvgMs", m.frameAvgMs); put("frameP90Ms", m.frameP90Ms)
                put("frames", m.frames); put("chargeDeltaUah", m.chargeDeltaUah)
                put("levelStart", m.levelStart); put("levelEnd", m.levelEnd)
                put("ops", m.ops); put("device", m.device)
            })
        }
        file.writeText(arr.toString(2))
    }

    fun exportText(list: List<Measurement>): String {
        val arr = JSONArray()
        list.forEach { m ->
            arr.put(JSONObject().apply {
                put("id", m.id); put("at", m.at); put("durationMs", m.durationMs); put("effort", m.effort)
                put("pssKb", m.pssKb); put("frameAvgMs", m.frameAvgMs); put("frameP90Ms", m.frameP90Ms)
                put("frames", m.frames); put("chargeDeltaUah", m.chargeDeltaUah)
                put("drainMahPerHour", m.drainMahPerHour)
                put("levelStart", m.levelStart); put("levelEnd", m.levelEnd)
                put("ops", m.ops); put("device", m.device)
            })
        }
        return JSONObject().apply {
            put("app", "Curve Lab"); put("format", 1)
            put("method", "Bounded run at the selected effort level. PSS sampled once at the end; " +
                "frame durations from FrameMetricsAggregator on this activity; charge from " +
                "BATTERY_PROPERTY_CHARGE_COUNTER, which is coarse and may not move at all on a short run.")
            put("measurements", arr)
        }.toString(2)
    }
}
