package dev.simomistralii.curvelab.core

/**
 * The single boundary to the Rust core.
 *
 * The core is Rust: secp256k1 field and point arithmetic, SEC1, Base58Check,
 * Bech32/Bech32m, BIP-32, ECDSA with RFC-6979 nonces, the discrete-logarithm
 * searches on both the toy curves and secp256k1 itself, and the timing
 * measurement. See native/src/lib.rs for the dispatch table.
 */
object Native {
    private val loaded: Boolean = runCatching { System.loadLibrary("curvelab") }.isSuccess

    fun available(): Boolean = loaded

    const val OP_INSPECT = 0
    const val OP_SELFTEST = 1
    const val OP_POINTS = 2
    const val OP_TRACE = 3
    const val OP_JOB_NEW = 4
    const val OP_JOB_STEP = 5
    const val OP_JOB_CANCEL = 6
    const val OP_TIMING_NEW = 7
    const val OP_ENGINE = 8
    const val OP_XPUB_PARSE = 9
    const val OP_XPUB_DERIVE = 10

    // The lab tools. These existed in the core with no way in from the app:
    // the hashes every address is built on, the encodings in both directions,
    // a SEC1 point taken apart, BIP-340 verification, the taproot tweak, a
    // scriptPubKey read out, and a run of addresses from one xpub.
    const val OP_HASH = 11
    const val OP_CODEC = 12
    const val OP_SEC1 = 13
    const val OP_SCHNORR_VERIFY = 14
    const val OP_TAPROOT = 15
    const val OP_SCRIPT = 16
    const val OP_XPUB_SCAN = 17

    /** The longest run op 17 will walk, mirroring MAX_SCAN in native/src/lib.rs. */
    const val MAX_SCAN = 100

    /**
     * What a size would cost, for any size, including the ones no engine will
     * ever run. [MAX_BITS] is where a run stops; this is how far the question
     * can still be asked, and 256 is the size the whole app is really about.
     */
    const val OP_COST = 18
    const val MAX_QUOTED_BITS = 256

    /**
     * The interval sizes the attack engine carries, mirroring MIN_BITS and
     * MAX_BITS in native/src/toy.rs. Op 4 returns both in its answer and refuses
     * anything outside them, so these are for drawing the control, not for
     * deciding: the core has the last word.
     *
     * 63 rather than 64 because the order crosses the JNI boundary as a JSON
     * number and is read here as a signed 64-bit Long.
     */
    const val MIN_BITS = 8
    const val MAX_BITS = 63
    // The smallest interval a secp256k1 run takes. The curve there is always
    // 256 bits; this is the width of the interval the key was drawn from, so
    // nothing above caps it.
    const val MIN_KEY_BITS = 1

    @JvmStatic private external fun nativeCall(op: Int, input: String): String

    fun call(op: Int, input: String): String =
        if (loaded) nativeCall(op, input)
        else """{"ok":false,"error":"native core not available on this build"}"""

    fun engineName(): String = runCatching {
        org.json.JSONObject(call(OP_ENGINE, "")).optString("engine", "unavailable")
    }.getOrDefault("unavailable")
}
