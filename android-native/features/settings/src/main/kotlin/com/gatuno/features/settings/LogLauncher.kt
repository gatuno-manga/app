package com.gatuno.features.settings

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager

/** Starts the app that gets the logs or the link to the source (`SET-C14`). A test replaces it. */
interface LogLauncher {
    /** Opens the share sheet over [share]; false when no app can receive it. */
    fun share(share: Intent): Boolean

    /** Opens the app that shows the file or the address of [view]; false when there is none. */
    fun open(view: Intent): Boolean
}

/** Over the intents of the system. [context] is the Activity, which the share sheet opens over. */
internal class SystemLogLauncher(
    private val context: Context,
) : LogLauncher {
    /** A share sheet with no app in it opens all the same, so the apps are asked for first (`SET-G4`). */
    override fun share(share: Intent): Boolean {
        val receivers = context.packageManager.queryIntentActivities(share, PackageManager.MATCH_DEFAULT_ONLY)
        return receivers.isNotEmpty() && start(Intent.createChooser(share, null))
    }

    override fun open(view: Intent): Boolean = start(view)

    private fun start(intent: Intent): Boolean =
        try {
            context.startActivity(intent)
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            // The app that answers does not let others start it.
            false
        }
}
