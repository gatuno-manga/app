package com.gatuno.core

import android.content.Context

/**
 * Hands the application [Context] to rustls-platform-verifier, which then validates TLS
 * certificates through Android. It trusts the CAs in the store of the device (`AndroidCAStore`),
 * system and user-installed, whatever the network security config of the app lists.
 *
 * The verifier reads that store once per process, at the first certificate it checks, and has no
 * way to read it again (0.7.1). A CA installed or removed later counts from the next start of the
 * process, and a new HTTP or MQTT client does not change that (#921). The app therefore ends its
 * process when the CAs changed (#924, `CaChangeRestart` of `:app`).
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
