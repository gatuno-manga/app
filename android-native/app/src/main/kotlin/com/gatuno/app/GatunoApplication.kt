package com.gatuno.app

import android.app.Application
import com.gatuno.core.PlatformVerifier
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.device.ResumedActivityHolder

/**
 * Process entry point. Initialises the TLS trust layer before anything can open a
 * connection; a failure here is left to crash, since no server could be reached anyway.
 * Registers the holder of the resumed Activity that every port implementation asks (#544), and
 * the count of started Activities behind the lifecycle value (#652): both before any Activity
 * starts, because `Core` is built later and an Activity that already started must count.
 * Runs headless (no Activity), as workers and services need it (#331 decision 8).
 */
class GatunoApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        PlatformVerifier.init(applicationContext)
        ResumedActivityHolder.register(this)
        DeviceValues.register(this)
    }
}
