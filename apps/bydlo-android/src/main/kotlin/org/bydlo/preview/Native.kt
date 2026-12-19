package org.bydlo.preview

/**
 * The connection lives in Rust (apps/bydlo-android/src/vpn.rs). Nothing here starts unless the
 * window asked for a connection and the safety policy allowed it. `run`, `watch` and `end`
 * block: never call them on the main thread.
 */
object Native {
    // Reasons for end().
    const val USER = 0
    const val PERMISSION = 1
    const val INTERFACE = 2
    const val EXCLUDED_APP = 3

    init {
        // NativeActivity has already loaded it; this makes the methods below visible.
        System.loadLibrary("bydlo_android")
    }

    /** `key value` lines for VpnService.Builder, or null if no connection waits. */
    external fun begin(): String?

    /** Starts the engine on the interface. Rust duplicates the descriptor. */
    external fun run(tun: Int): Boolean

    /** Returns when the engine no longer runs, for any reason. */
    external fun watch()

    external fun end(reason: Int)
}
