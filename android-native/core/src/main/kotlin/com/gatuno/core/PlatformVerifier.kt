package com.gatuno.core

import android.content.Context

/**
 * Hands the application [Context] to rustls-platform-verifier, which then validates TLS
 * certificates through Android, following the host app's network security config for
 * which CAs (system, user-installed) are trusted.
 */
object PlatformVerifier {
    init {
        System.loadLibrary("gatuno_ffi")
    }

    /**
     * Must run once before the Rust core opens its first TLS connection. Throws
     * `RuntimeException` when the Rust side cannot initialise the verifier.
     */
    @JvmStatic
    external fun init(context: Context)
}
