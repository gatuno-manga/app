package com.gatuno.app

import android.app.Application
import com.gatuno.app.background.DownloadsWorkWatcher
import com.gatuno.app.background.applyDownloadsSchedule
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.PlatformVerifier
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.device.ResumedActivityHolder
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch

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
        // The queue is run by one unique work, enqueued when "queue has work" becomes true (#569).
        val watcher = DownloadsWorkWatcher(ProcessCoreStart(this)) { applyDownloadsSchedule(this, it) }
        CoroutineScope(SupervisorJob() + Dispatchers.Default).launch { watcher.watch() }
    }
}
