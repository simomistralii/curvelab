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

    // Relative to the module directory, which is where Gradle runs a unit test.
    // It used to be an absolute path from the machine the screenshots were first
    // made on, so the test failed anywhere else -- which is why CI never ran it.
    private val outDir = File(System.getProperty("curvelab.screenshots") ?: "../screenshots")
        .apply { mkdirs() }

    // ---- toy curve helpers so the visualiser has real points to draw ----
    private val p = 97L
    private fun inv(a: Long): Long { var t = 0L; var nt = 1L; var r = p; var nr = ((a % p) + p) % p
        while (nr != 0L) { val q = r / nr; val x = t - q * nt; t = nt; nt = x; val y = r - q * nr; r = nr; nr = y }
        return ((t % p) + p) % p }
    private fun add(a: Pair<Long, Long>?, b: Pair<Long, Long>?): Pair<Long, Long>? {
        if (a == null) return b; if (b == null) return a
        val lam = if (a.first == b.first) {
            if (((a.second + b.second) % p) == 0L) return null
            ((3 * a.first * a.first) * inv(2 * a.second)) % p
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
        // y^2 = x^3 + 7 mod 97: 79 points, prime order, so G generates them all.
        val g = Pair(1L, 28L)
        val points = JSONArray()
        for (x in 0 until 97) for (y in 0 until 97) {
            if ((y * y) % p == ((x * x * x + 7) % p)) points.put(JSONArray().put(x).put(y))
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
        // The real output of the Rust core, dumped by /tmp/bench --bin dump.
        val selftest = JSONObject(
            javaClass.classLoader!!.getResourceAsStream("selftest.json")!!.readBytes().decodeToString()
        )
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
                2 -> JSONObject().put("ok", true).put("points", points)
                    .put("p", 97).put("a", 0).put("b", 7).put("order", 79)
                    .put("gx", 1).put("gy", 28).put("equation", "y^2 = x^3 + 7 mod 97").toString()
                3 -> JSONObject().put("ok", true).put("k", k).put("steps", steps).toString()
                4 -> """{"ok":true,"job":1,"order":16777259,"bits":24,"k":4242,"target":[11,42],"kind":"bsgs","min_bits":8,"max_bits":63,"expected_ops":6144,"worst_ops":8192,"table_entries":4097,"table_bytes":163880,"p":16777259,"equation":"y^2 = x^3 + 7 mod 16777259"}"""
                5 -> """{"ok":true,"done":true,"ops":4479,"table":4097,"giants":382,"m":4097,"found":4242,"giant_total":4097,"table_bytes":163880,"pts":[]}"""
                8 -> """{"ok":true,"engine":"secp256k1-rust"}"""
                9 -> """{"ok":true,"network":"mainnet","depth":2,"child":2147483648,"fingerprint":"3442193e","chain":"873dff81c02f525623fd1fe5167eac3a55a049de3d314bb42ee227ffed37d508","pubkey":"03a34b99f22c790c4e36b2b3c2c35a36db06226e41c692fc82b8b56ac1c540c5bd","p2wpkh":"bc1qrp33g0q5c5txsp9arysrx4k6zdkfs4nce4xj0gdcccefvpysxf3qccfmv3","p2pkh":"1JQheacLPdM5ySCkrZkV66G2ApAXe1mqLj","p2tr":"bc1p0xlxvlhemja6c4dqv22uapctqupfhlxm9h8z3k2e72q4k9hcz7vqzk5jj0"}"""
                10 -> """{"ok":true,"path":"0","xpub":"xpub6ASuArnXKPbfEwhqN6e3mwBcDTgzisQN1wXN9BJcM47sSikHjJf3UFHKkNAWbWMiGj7Wf5uMash7SyYq527Hqck2AxYysAA7xmALppuCkwQ","depth":3,"pubkey":"02f8b6c1d1f4e2a4f0b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f60718293a4b5c","p2wpkh":"bc1qar0srrr7xfkvy5l643lydnw9re59gtzzwf5mdq","p2pkh":"1BvBMSEYstWetqTFn5Au4m4GFg7xJaNVN2","p2tr":"bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr","children":[{"index":0,"pubkey":"02aa","p2wpkh":"bc1qchild0aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},{"index":1,"pubkey":"02bb","p2wpkh":"bc1qchild1bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"},{"index":2,"pubkey":"02cc","p2wpkh":"bc1qchild2cccccccccccccccccccccccccccccccccc"}]}"""
                else -> """{"ok":false,"error":"not rendered"}"""
            }
        }
    }

    private fun shoot(
        name: String,
        lang: dev.simomistralii.curvelab.ui.Lang = dev.simomistralii.curvelab.ui.Lang.EN,
        content: @androidx.compose.runtime.Composable () -> Unit,
    ) {
        cannedCore()
        compose.setContent {
            dev.simomistralii.curvelab.ui.DirectionalContent(lang) {
                CurveLabTheme(dark = true) {
                    Box(Modifier.fillMaxSize().background(Ink).testTag("root")) {
                        content()
                    }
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
    @Test fun visualiser() = shoot("02-visualiser") { VisualiserScreen(AppModel(ApplicationProvider.getApplicationContext()), initialStep = 4) }
    @Test fun attacks() = shoot("03-attacks") { AttacksScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun watchlist() = shoot("04-watchlist") { WatchlistScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun selftest() = shoot("05-selftest") { SelftestScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun timing() = shoot("06-timing") { TimingScreen(AppModel(ApplicationProvider.getApplicationContext())) }

    @Test fun explorer() = shoot("07-bip32") {
        ExplorerScreen(AppModel(ApplicationProvider.getApplicationContext()))
    }

    private fun seeded(): AppModel {
        val m = AppModel(ApplicationProvider.getApplicationContext())
        m.addRun("bsgs", 16, 65287, 812, 46, 4242, "Normal", false)
        m.addRun("kangaroo", 16, 65287, 1490, 88, 4242, "Normal", false)
        m.addRun("brute", 16, 65287, 4242, 260, 4242, "Normal", false)
        return m
    }

    @Test fun history() = shoot("08-history") { HistoryScreen(seeded()) }
    @Test fun wall() = shoot("09-wall") { WallScreen(seeded()) }
    @Test fun race() = shoot("10-race") { RaceScreen(seeded()) }
    @Test fun measurements() = shoot("11-measurements") { MeasurementsScreen(AppModel(ApplicationProvider.getApplicationContext())) }
    @Test fun arabicInspector() = shoot("12-inspector-ar", dev.simomistralii.curvelab.ui.Lang.AR) {
        InspectorScreen(AppModel(ApplicationProvider.getApplicationContext()),
            initialAddress = "bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4")
    }
}
