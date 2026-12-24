package com.gatuno.app

import android.Manifest.permission.POST_NOTIFICATIONS
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.LaunchedEffect
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.repeatOnLifecycle
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.app.background.DownloadsForegroundService
import com.gatuno.app.background.NotificationPermissionAsk
import com.gatuno.app.background.queueWork
import com.gatuno.app.logs.ShareSheetLogExport
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupHost
import com.gatuno.app.startup.StartupState
import com.gatuno.app.startup.SystemAppDataCleaner
import com.gatuno.app.startup.keepSplashWhile
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.Work
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.HomeRoute

/**
 * Follows the init contract (#564): the system splash stays until the `Core` accessor answers,
 * then the app is shown, or the init-error screen.
 *
 * The app is the screen the registry returns for the home destination, in a navigation-compose
 * host whose one route is the home route, so the screen's owner is a `NavBackStackEntry`.
 * The back stack, the tabs and `open(destination)` are the host of #398, which takes the `Core`.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val registry = FeatureRegistry.load()
        val home =
            requireNotNull(registry.screen(Destination.Home)) {
                "No feature shows the home destination: ${registry.ids}"
            }
        val startup =
            Startup(ProcessCoreStart(applicationContext), ShareSheetLogExport(this), SystemAppDataCleaner(this))
        val ask = notificationAsk()
        setContent {
            StartupHost(startup) { core ->
                LaunchedEffect(core) { whileVisible(core, ask) }
                val navController = rememberNavController()
                NavHost(navController = navController, startDestination = HomeRoute) {
                    composable<HomeRoute> { home(ScreenContext(core)) }
                }
            }
        }
        keepSplashWhile { startup.state == StartupState.Starting }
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
