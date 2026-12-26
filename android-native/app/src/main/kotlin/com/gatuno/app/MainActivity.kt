package com.gatuno.app

import android.Manifest.permission.POST_NOTIFICATIONS
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.gatuno.app.background.DownloadsForegroundService
import com.gatuno.app.background.NotificationPermissionAsk
import com.gatuno.app.background.queueWork
import com.gatuno.app.background.renewPeriodicCheck
import com.gatuno.app.logs.ShareSheetLogExport
import com.gatuno.app.shell.AppThemeHost
import com.gatuno.app.shell.LockedWindow
import com.gatuno.app.shell.ReturnGate
import com.gatuno.app.shell.ShellCovers
import com.gatuno.app.shell.ShellDeps
import com.gatuno.app.shell.ShellHost
import com.gatuno.app.shell.ShellOptions
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupHost
import com.gatuno.app.startup.StartupState
import com.gatuno.app.startup.SystemAppDataCleaner
import com.gatuno.app.startup.keepSplashWhile
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Work
import com.gatuno.core.stream.lockEnabled
import com.gatuno.core.stream.lockStatus
import com.gatuno.core.stream.navigationState
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.slot.FeatureSlot
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch

/**
 * Follows the init contract (#564): the system splash stays until the `Core` accessor answers,
 * then the app is shown, or the init-error screen.
 *
 * The app is the shell of #398: the saved theme, the navigation host with its tabs and rail, and
 * the cover slot, which `app-lock` fills with its lock cover when it provides one.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        // Before anything is drawn, and until the core says that the lock is off.
        val lockedWindow = LockedWindow(window)
        val lockCover = registry.slot(FeatureSlot.LockCover)
        val startup =
            Startup(ProcessCoreStart(applicationContext), ShareSheetLogExport(this), SystemAppDataCleaner(this))
        val ask = notificationAsk()
        val gate = ReturnGate(this, DeviceValues::lifecycle)
        gate.setContent {
            StartupHost(startup) { core ->
                LaunchedEffect(core) { gate.follow(core.app().navigationState()) }
                LaunchedEffect(core) { lockedWindow.follow(core.app().lockEnabled(), core.app().lockStatus()) }
                LaunchedEffect(core) { whileVisible { runDownloads(core) } }
                LaunchedEffect(core) { whileVisible { askForNotifications(core, gate, ask) } }
                AppThemeHost(core) {
                    val deps = remember(core) { ShellDeps(core, registry, gate = gate) }
                    val covers = remember(core) { ShellCovers(locked = lockCover?.let { cover -> { cover(core) } }) }
                    ShellHost(deps, options = ShellOptions(covers))
                }
            }
        }
        keepSplashWhile { startup.state == StartupState.Starting }
    }

    /** The periodic check of new chapters goes on also when its job was lost, from here at the latest (#888). */
    override fun onStart() {
        super.onStart()
        lifecycleScope.launch(Dispatchers.Default) { renewPeriodicCheck(applicationContext) }
    }

    /** The request of `DOWN-C11`; registered here because an Activity registers its launchers before it starts. */
    private fun notificationAsk(): NotificationPermissionAsk {
        val permission =
            registerForActivityResult(ActivityResultContracts.RequestPermission()) { /* a denial changes nothing */ }
        return NotificationPermissionAsk(
            isGranted = {
                ContextCompat.checkSelfPermission(this, POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
            },
            request = { permission.launch(POST_NOTIFICATIONS) },
        )
    }

    /** Runs [work] each time this Activity becomes visible, until it no longer is. */
    private suspend fun whileVisible(work: suspend () -> Unit) =
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) { work() }

    /**
     * Starts the downloads service while the queue has work, which the system allows only from the
     * foreground. With the app closed the Worker runs the queue.
     */
    private suspend fun runDownloads(core: Core) =
        core.downloads().queueWork().collect { work ->
            if (work == Work.PENDING) DownloadsForegroundService.start(this)
        }

    /**
     * Asks for the notification permission once per process, when the queue has work (`DOWN-C11`). The
     * question of the system lies above everything of the app, so it waits until no cover is shown.
     */
    private suspend fun askForNotifications(
        core: Core,
        gate: ReturnGate,
        ask: NotificationPermissionAsk,
    ) {
        val clear = snapshotFlow { gate.clear }
        combine(core.downloads().queueWork(), clear) { work, open -> open && work == Work.PENDING }.first { it }
        ask.onQueueHasWork()
    }
}
