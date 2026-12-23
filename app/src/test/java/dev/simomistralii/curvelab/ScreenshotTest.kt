package dev.simomistralii.curvelab

import android.graphics.Bitmap
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.activity.ComponentActivity
import androidx.test.core.app.ApplicationProvider
import dev.simomistralii.curvelab.core.Core
import dev.simomistralii.curvelab.ui.*
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * Renders the real composables off-device so the UI can be looked at without a
 * phone. The native core is replaced through the Core seam with canned answers
 * that match what the Rust core returns; the layout, type, colour and spacing
 * are the real ones.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33], qualifiers = "w411dp-h891dp-xxhdpi")
class ScreenshotTest {

    @get:Rule
    val compose = createAndroidComposeRule<ComponentActivity>()

    private val outDir = File("/workspace/curvelab/screenshots").apply { mkdirs() }

    // ---- toy curve helpers so the visualiser has real points to draw ----
    private val p = 97L
    private fun inv(a: Long): Long { var t = 0L; var nt = 1L; var r = p; var nr = ((a % p) + p) % p
        while (nr != 0L) { val q = r / nr; val x = t - q * nt; t = nt; nt = x; val y = r - q * nr; r = nr; nr = y }
        return ((t % p) + p) % p }
    private fun add(a: Pair<Long, Long>?, b: Pair<Long, Long>?): Pair<Long, Long>? {
        if (a == null) return b; if (b == null) return a
        val lam = if (a.first == b.first) {
            if (((a.second + b.second) % p) == 0L) return null
            ((3 * a.first * a.first + 2) * inv(2 * a.second)) % p
        } else ((b.second - a.second) * inv(b.first - a.first)) % p
        val x = ((lam * lam - a.first - b.first) % p + p) % p
        val y = ((lam * (a.first - x) - a.second) % p + p) % p
        return Pair(x, y)
    }
    private fun mul(k: Long, base: Pair<Long, Long>): Pair<Long, Long>? {
        var r: Pair<Long, Long>? = null; var acc: Pair<Long, Long>? = base; var kk = k
        while (kk > 0) { if (kk and 1L == 1L) r = add(r, acc); acc = add(acc, acc); kk = kk shr 1 }
        return r
    }

    private fun cannedCore() {
        val g = Pair(3L, 6L)
        val points = JSONArray()
        for (x in 0 until 97) for (y in 0 until 97) {
            if ((y * y) % p == ((x * x * x + 2 * x + 3) % p)) points.put(JSONArray().put(x).put(y))
        }
        val steps = JSONArray()
        fun pt(a: Pair<Long, Long>?): Any =
            if (a == null) JSONObject.NULL else JSONArray().put(a.first).put(a.second)
        var acc: Pair<Long, Long>? = null
        val k = 13L
        for (bit in 3 downTo 0) {
            val from = acc
            acc = add(acc, acc)
            steps.put(JSONObject().apply {
                put("op", if (from == null) "start" else "double"); put("bit", bit)
                put("from", pt(from)); put("to", pt(acc)); put("accum", pt(acc))
            })
            if ((k shr bit) and 1L == 1L) {
                val f2 = acc
                acc = add(acc, g)
                steps.put(JSONObject().apply {
                    put("op", "add"); put("bit", bit)
                    put("from", pt(f2)); put("to", pt(acc)); put("accum", pt(acc))
                })
            }
        }
        val selftest = JSONObject().apply {
            put("passed", 24); put("total", 25)
            put("checks", JSONArray().apply {
                listOf(
                    Triple("SHA-256 of \"abc\"", "ba7816bf...15ad", true),
                    Triple("BIP-32 vector 1: master key", "xprv9s21ZrQH...rMPHi", true),
                    Triple("P2WPKH address of the key 1", "bc1qw508d6...v8f3t4", true),
                    Triple("ECDSA: signature is low-S", "s = 5f2c...9a11", true),
                    Triple("BIP-350: v1 with a bech32 checksum is rejected", "must use bech32m", true),
                    Triple("ECDSA nonce vs RFC vector", "no external vector yet", false),
                ).forEach { (name, actual, pass) ->
                    put(JSONObject().apply {
                        put("name", name); put("expected", "published"); put("actual", actual)
                        put("pass", pass); put("source", if (pass) "BIP-32" else "gap")
                    })
                }
            })
        }
        val inspect = JSONObject().apply {
            put("ok", true); put("kind", "P2WPKH"); put("network", "mainnet")
            put("payload", "751e76e8199196d454941c45d1b3a323f1433bd6")
            put("script", "0014751e76e8199196d454941c45d1b3a323f1433bd6")
            put("spend", JSONArray().put("Spendable with an ECDSA signature from the private key behind the 20-byte key hash.")
                .put("The public key is revealed in the witness of the first spend."))
            put("notes", JSONArray().put("Bech32 (BIP-173) checksum."))
        }
        Core.call = { op, _ ->
            when (op) {
                0 -> inspect.toString()
                1 -> selftest.toString()
                2 -> JSONObject().put("ok", true).put("points", points).toString()
                3 -> JSONObject().put("ok", true).put("k", k).put("steps", steps).toString()
                8 -> """{"ok":true,"engine":"secp256k1-rust"}"""
                else -> """{"ok":false,"error":"not rendered"}"""
            }
        }
    }

    private fun shoot(name: String, content: @androidx.compose.runtime.Composable () -> Unit) {
        cannedCore()
        val model = AppModel(ApplicationProvider.getApplicationContext())
        compose.setContent {
            CurveLabTheme(dark = true) {
                Box(Modifier.fillMaxSize().background(Ink).testTag("root")) {
                    content()
                }
            }
        }
        compose.waitForIdle()
        val activity = compose.activity
        val root = activity.findViewById<android.view.View>(android.R.id.content)
        val w = if (root.width > 0) root.width else 1233
        val h = if (root.height > 0) root.height else 2673
        root.measure(
            android.view.View.MeasureSpec.makeMeasureSpec(w, android.view.View.MeasureSpec.EXACTLY),
            android.view.View.MeasureSpec.makeMeasureSpec(h, android.view.View.MeasureSpec.EXACTLY)
        )
        root.layout(0, 0, w, h)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        root.draw(android.graphics.Canvas(bmp))
        File(outDir, "$name.png").outputStream().use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun inspector() = shoot("01-inspector") { InspectorScreen(AppModel(ApplicationProvider.getApplicationContext()), initialAddress = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4") }
    @Test fun visualiser() = shoot("02-visualiser") { VisualiserScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun attacks() = shoot("03-attacks") { AttacksScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun watchlist() = shoot("04-watchlist") { WatchlistScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun selftest() = shoot("05-selftest") { SelftestScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun timing() = shoot("06-timing") { TimingScreen(AppModel(ApplicationProvider.getApplicationContext())) }
}
