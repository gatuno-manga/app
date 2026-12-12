package com.gatuno.app

import android.app.Application
import com.gatuno.core.PlatformVerifier
import com.gatuno.core.device.ResumedActivityHolder

/**
 * Process entry point. Initialises the TLS trust layer before anything can open a
 * connection; a failure here is left to crash, since no server could be reached anyway.
 * Registers the holder of the resumed Activity that every port implementation asks (#544).
 * Runs headless (no Activity), as workers and services need it (#331 decision 8).
 */
class GatunoApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        PlatformVerifier.init(applicationContext)
        ResumedActivityHolder.register(this)
    }
}
