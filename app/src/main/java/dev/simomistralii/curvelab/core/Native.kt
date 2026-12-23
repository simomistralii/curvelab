package dev.simomistralii.curvelab.core

/**
 * The single boundary to the Rust core.
 *
 * The core is Rust: secp256k1 field and point arithmetic, SEC1, Base58Check,
 * Bech32/Bech32m, BIP-32, ECDSA with RFC-6979 nonces, the toy attack engine
 * and the timing measurement. See native/src/lib.rs for the dispatch table.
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

    @JvmStatic private external fun nativeCall(op: Int, input: String): String

    fun call(op: Int, input: String): String =
        if (loaded) nativeCall(op, input)
        else """{"ok":false,"error":"native core not available on this build"}"""

    fun engineName(): String = runCatching {
        org.json.JSONObject(call(OP_ENGINE, "")).optString("engine", "unavailable")
    }.getOrDefault("unavailable")
}
