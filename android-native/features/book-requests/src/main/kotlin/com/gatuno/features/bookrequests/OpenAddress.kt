package com.gatuno.features.bookrequests

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.core.net.toUri
import com.gatuno.core.ids.LinkTarget

/**
 * Opens [link] in the app of the device that shows web pages (`REQ-C4`). The core checked it; with
 * no app for it nothing happens.
 */
internal fun Context.openAddress(link: LinkTarget) {
    // In a task of its own: the page is not a screen of this app.
    val view = Intent(Intent.ACTION_VIEW, link.value.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        startActivity(view)
    } catch (_: ActivityNotFoundException) {
        // No app shows web pages.
    } catch (_: SecurityException) {
        // The app that answers does not let others open it.
    }
}
