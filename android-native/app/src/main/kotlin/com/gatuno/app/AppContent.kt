package com.gatuno.app

import androidx.activity.ComponentActivity
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.Lifecycle.State
import androidx.lifecycle.repeatOnLifecycle
import com.gatuno.app.background.DownloadsForegroundService
import com.gatuno.app.background.NotificationPermissionAsk
import com.gatuno.app.background.queueWork
import com.gatuno.app.shell.AppThemeHost
import com.gatuno.app.shell.DestinationTable
import com.gatuno.app.shell.LockedWindow
import com.gatuno.app.shell.OpenRequests
import com.gatuno.app.shell.ReturnGate
import com.gatuno.app.shell.RustDestinationTable
import com.gatuno.app.shell.ShellCovers
import com.gatuno.app.shell.ShellDeps
import com.gatuno.app.shell.ShellHost
import com.gatuno.app.shell.ShellOptions
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupHost
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.ffi.Work
import com.gatuno.core.stream.lockEnabled
import com.gatuno.core.stream.lockStatus
import com.gatuno.core.stream.navigationState
import com.gatuno.featureapi.AppRelaunch
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.slot.FeatureSlot
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first

/** What [AppContent] is built over. The last two are native or of the process, so a test gives its own. */
internal data class AppParts(
    val registry: FeatureRegistry,
    val ask: NotificationPermissionAsk,
    val table: DestinationTable = RustDestinationTable,
    val requests: OpenRequests = OpenRequests(),
    val relaunch: AppRelaunch = AppRelaunch.None,
    val lifecycle: () -> Lifecycle = DeviceValues::lifecycle,
)

/**
 * The content of the one Activity: the shell of #398 over the `Core`, behind the gate of a return, in a
 * window that is secure from here on until the core says that the lock is off. Make it in `onCreate`,
 * before anything is drawn.
 */
@MainThread
internal class AppContent(
    private val activity: ComponentActivity,
    private val parts: AppParts,
) {
    private val lockedWindow = LockedWindow(activity.window)
    private val gate = ReturnGate(activity, parts.lifecycle)
    private val lockCover = parts.registry.slot(FeatureSlot.LockCover)

    fun show(startup: Startup) =
        gate.setContent {
            StartupHost(startup) { core ->
                Watches(core)
                AppThemeHost(core) {
                    val deps = remember(core) { shellDeps(core) }
                    val covers = remember(core) { ShellCovers(locked = lockCover?.let { cover -> { cover(core) } }) }
                    ShellHost(deps, options = ShellOptions(covers))
                }
            }
        }

    private fun shellDeps(core: Core) =
        ShellDeps(
            core,
            parts.registry,
            parts.table,
            gate = gate,
            requests = parts.requests,
            relaunch = parts.relaunch,
        )

    @Composable
    private fun Watches(core: Core) {
        LaunchedEffect(core) { gate.follow(core.app().navigationState()) }
        LaunchedEffect(core) { lockedWindow.follow(core.app().lockEnabled(), core.app().lockStatus()) }
        LaunchedEffect(core) { whileVisible { runDownloads(core) } }
        LaunchedEffect(core) { whileVisible { askForNotifications(core) } }
    }

    /** Runs [work] each time the Activity becomes visible, until it no longer is. */
    private suspend fun whileVisible(work: suspend () -> Unit) =
        activity.lifecycle.repeatOnLifecycle(State.STARTED) { work() }

    /**
     * Starts the downloads service while the queue has work, which the system allows only from the
     * foreground. With the app closed the Worker runs the queue.
     */
    private suspend fun runDownloads(core: Core) =
        core.downloads().queueWork().collect { work ->
            if (work == Work.PENDING) DownloadsForegroundService.start(activity)
        }

    /**
     * Asks for the notification permission once per process, when the queue has work (`DOWN-C11`). The
     * question of the system lies above everything of the app, so it waits until no cover is shown.
     */
    private suspend fun askForNotifications(core: Core) {
        val clear = snapshotFlow { gate.clear }
        combine(core.downloads().queueWork(), clear) { work, open -> open && work == Work.PENDING }.first { it }
        parts.ask.onQueueHasWork()
    }
}
