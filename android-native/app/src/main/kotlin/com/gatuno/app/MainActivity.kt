package com.gatuno.app

import android.Manifest.permission.POST_NOTIFICATIONS
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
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
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Work
import com.gatuno.core.stream.lockEnabled
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.slot.FeatureSlot
import kotlinx.coroutines.Dispatchers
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
        setContent {
            StartupHost(startup) { core ->
                LaunchedEffect(core) { lockedWindow.follow(core.app().lockEnabled()) }
                LaunchedEffect(core) { whileVisible(core, ask) }
                AppThemeHost(core) {
                    val deps = remember(core) { ShellDeps(core, registry) }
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

    /**
     * While this Activity is visible and the queue has work: ask for the notification permission
     * once per process (`DOWN-C11`) and start the downloads service, which the system allows only
     * from the foreground. With the app closed the Worker runs the queue.
     */
    private suspend fun whileVisible(
        core: Core,
        ask: NotificationPermissionAsk,
    ) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            core.downloads().queueWork().collect { work ->
                if (work == Work.PENDING) {
                    ask.onQueueHasWork()
                    DownloadsForegroundService.start(this@MainActivity)
                }
            }
        }
    }
}
