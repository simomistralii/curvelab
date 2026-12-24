package dev.simomistralii.curvelab.share

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import androidx.core.content.FileProvider
import dev.simomistralii.curvelab.data.RunRecord
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Renders one measured run to a shareable image.
 *
 * The caveat is drawn by the same function that draws the numbers, and the card
 * is not produced at all if there is no caveat text, so a card can never travel
 * without it.
 */
object ProofCard {
    // The card is an image that leaves the app, so its caveat follows the
    // language the app is set to rather than going out in English whatever the
    // rest of the screen said.
    private fun caveat(lang: String, run: RunRecord): String =
        if (run.curve == "secp256k1") when (lang) {
            // The curve was the real one. What was small is the interval the
            // key came from, and the card has to say which, or the number on it
            // reads as an attack on a real key.
            "fr" -> "Courbe secp256k1, clé tirée d'un intervalle de ${run.bits} bits. Une vraie clé vient " +
                "du groupe entier, qui demande environ 2^128 opérations. Mesuré sur l'appareil nommé ci-dessus, par cette application."
            "ar" -> "منحنى secp256k1، ومفتاح مسحوب من فترة ${run.bits} بت. المفتاح الحقيقي يأتي من الزمرة " +
                "كاملة، وهو ما يحتاج نحو 2^128 عملية. مقيس على الجهاز المذكور أعلاه بهذا التطبيق."
            else -> "secp256k1, with the key drawn from a ${run.bits}-bit interval. A real key comes from the " +
                "whole group, which needs about 2^128 operations. Measured on the device named above, by this app."
        } else when (lang) {
            "fr" -> "Courbe jouet de ${run.bits} bits. Cela ne dit rien d'une clé de 256 bits, " +
                "qui demande environ 2^128 opérations. Mesuré sur l'appareil nommé ci-dessus, par cette application."
            "ar" -> "منحنى صغير من ${run.bits} بت. لا يقول هذا شيئًا عن مفتاح 256 بت " +
                "الذي يحتاج نحو 2^128 عملية. مقيس على الجهاز المذكور أعلاه بهذا التطبيق."
            else -> "A toy curve of ${run.bits} bits. It says nothing about a 256-bit key, " +
                "which needs about 2^128 operations. Measured on the device named above, by this app."
        }

    fun share(context: Context, run: RunRecord, device: String, lang: String = "en"): Result<File> = runCatching {
        val CAVEAT = caveat(lang, run)
        require(CAVEAT.isNotBlank()) { "the caveat must travel with the card" }
        val w = 1080
        val h = 1500
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        val c = Canvas(bmp)
        c.drawColor(Color.parseColor("#0B0F14"))

        val title = Paint().apply {
            color = Color.parseColor("#EDF2F7"); textSize = 64f; isAntiAlias = true
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val mono = Paint().apply {
            color = Color.parseColor("#EDF2F7"); textSize = 38f; isAntiAlias = true
            typeface = Typeface.MONOSPACE
        }
        val label = Paint().apply {
            color = Color.parseColor("#9FB0C3"); textSize = 32f; isAntiAlias = true
        }
        val accent = Paint().apply {
            color = Color.parseColor("#3DE0C0"); textSize = 40f; isAntiAlias = true
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        val warn = Paint().apply {
            color = Color.parseColor("#FFC46B"); textSize = 32f; isAntiAlias = true
        }

        var y = 110f
        c.drawText("Curve Lab", 60f, y, title); y += 60f
        c.drawText("measured run, not a model", 60f, y, label); y += 90f

        c.drawText("${run.kind.uppercase()}  ·  ${run.bits} bit curve", 60f, y, accent); y += 70f

        fun row(k: String, v: String) {
            c.drawText(k, 60f, y, label)
            c.drawText(v, 60f, y + 44f, mono)
            y += 104f
        }
        row("curve order", run.order.toString())
        row("group operations", run.ops.toString())
        row("wall clock", "${run.elapsedMs} ms")
        row("operations/second", String.format("%.0f", run.opsPerSec))
        row("answer", run.found?.toString() ?: if (run.capped) "capped, no answer" else "no answer")
        row("effort level", run.effort)
        row("device", device)
        row("when", SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US).format(Date(run.at)))

        // caveat block
        y += 20f
        val boxTop = y - 40f
        val paintBox = Paint().apply { color = Color.parseColor("#2A1F0E") }
        c.drawRect(40f, boxTop, w - 40f, boxTop + 300f, paintBox)
        var cy = boxTop + 56f
        c.drawText("Caveat, carried with the numbers", 64f, cy, warn); cy += 48f
        for (line in wrap(CAVEAT, 62)) {
            c.drawText(line, 64f, cy, warn); cy += 44f
        }

        c.drawText("github.com/simomistralii/curvelab", 60f, h - 50f, label)

        val dir = File(context.cacheDir, "share").apply { mkdirs() }
        val f = File(dir, "curvelab-run-${run.id}.png")
        FileOutputStream(f).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }

        val uri = FileProvider.getUriForFile(context, "${context.packageName}.files", f)
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "image/png"
            putExtra(Intent.EXTRA_STREAM, uri)
            putExtra(Intent.EXTRA_TEXT, "Measured with Curve Lab. Caveat: toy curve, 12-20 bits, says nothing about 256-bit keys.")
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        }
        context.startActivity(Intent.createChooser(intent, "Share proof card"))
        f
    }

    private fun wrap(text: String, width: Int): List<String> {
        val out = mutableListOf<String>()
        var line = StringBuilder()
        for (word in text.split(' ')) {
            if (line.length + word.length + 1 > width) { out.add(line.toString()); line = StringBuilder() }
            if (line.isNotEmpty()) line.append(' ')
            line.append(word)
        }
        if (line.isNotEmpty()) out.add(line.toString())
        return out
    }
}
