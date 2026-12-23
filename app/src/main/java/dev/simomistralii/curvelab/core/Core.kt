package dev.simomistralii.curvelab.core

/**
 * One seam between the UI and the native core.
 *
 * On a device this is [Native.call]. In an off-device render it is replaced
 * with canned answers so the screens can be drawn without the ARM library.
 * Nothing else in the app may call Native directly.
 */
object Core {
    var call: (Int, String) -> String = { op, input -> Native.call(op, input) }
}
