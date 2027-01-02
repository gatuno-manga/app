package com.gatuno.app

import android.app.Application
import com.gatuno.app.background.DownloadsWorkWatcher
import com.gatuno.app.background.PeriodicCheckWatcher
import com.gatuno.app.background.applyDownloadsSchedule
import com.gatuno.app.background.applyPeriodicCheck
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.trust.CaChangeRestart
import com.gatuno.app.trust.ThisProcess
import com.gatuno.app.trust.TrustStoreReceiver
import com.gatuno.core.PlatformVerifier
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.device.ResumedActivityHolder
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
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
    /** Ends the process when the CAs of the device changed (#924). */
    private val caChange by lazy {
        CaChangeRestart(MainScope(), Dispatchers.IO, ThisProcess(this))
    }

    override fun onCreate() {
        super.onCreate()
        PlatformVerifier.init(applicationContext)
        ResumedActivityHolder.register(this)
        DeviceValues.register(this)
        registerActivityLifecycleCallbacks(caChange)
        caChange.remember()
        TrustStoreReceiver(caChange).register(this)
        // The queue is run by one unique work, enqueued when "queue has work" becomes true (#569).
        val watcher = DownloadsWorkWatcher(ProcessCoreStart(this)) { applyDownloadsSchedule(this, it) }
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        scope.launch { watcher.watch() }
        // The periodic check of new chapters is scheduled while some book has automatic download on (#570).
        val periodic = PeriodicCheckWatcher(ProcessCoreStart(this)) { applyPeriodicCheck(this, it) }
        scope.launch { periodic.watch() }
    }
}
