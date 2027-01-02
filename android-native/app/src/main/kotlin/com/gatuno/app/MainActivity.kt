package com.gatuno.app

import android.Manifest.permission.POST_NOTIFICATIONS
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import com.gatuno.app.background.ACTION_OPEN_DOWNLOADS
import com.gatuno.app.background.NotificationPermissionAsk
import com.gatuno.app.background.renewPeriodicCheck
import com.gatuno.app.logs.ShareSheetLogExport
import com.gatuno.app.shell.OpenRequests
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.app.startup.Startup
import com.gatuno.app.startup.StartupState
import com.gatuno.app.startup.SystemAppDataCleaner
import com.gatuno.app.startup.keepSplashWhile
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureRegistry
import com.gatuno.featureapi.Relaunch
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
    internal val requests = OpenRequests()

    override fun onCreate(savedInstanceState: Bundle?) {
        // A process the user restarted (#924) was given the state the system would have kept.
        val saved = savedInstanceState ?: carriedState()
        super.onCreate(saved)
        enableEdgeToEdge()
        val content = AppContent(this, parts())
        val startup =
            Startup(ProcessCoreStart(applicationContext), ShareSheetLogExport(this), SystemAppDataCleaner(this))
        content.show(startup)
        keepSplashWhile { startup.state == StartupState.Starting }
        // One that is created again was given the intent before, and so was one that comes from the recent apps.
        val isNew = saved == null && intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0
        if (isNew) follow(intent)
        saved?.let(requests::restore)
    }

    private fun parts() = AppParts(FeatureRegistry.load(), notificationAsk(), requests = requests, relaunch = ::restart)

    private fun restart(how: Relaunch) =
        relaunch(if (how == Relaunch.SAME_PLACE) Bundle().also(::onSaveInstanceState) else null)

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        requests.save(outState)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    /** The notification of the downloads opens their page (#986). */
    private fun follow(intent: Intent) {
        if (intent.action == ACTION_OPEN_DOWNLOADS) requests.ask(Destination.Library)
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
}
