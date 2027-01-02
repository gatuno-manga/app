package com.gatuno.features.bookrequests

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.core.net.toUri

private val Web = setOf("http", "https")

/**
 * Opens [address] in the app of the device that shows web pages (`REQ-C4`). The user typed it, so it
 * may be anything: what is no web address with a host, or has no app, opens nothing.
 */
internal fun Context.openAddress(address: String) {
    val uri = address.trim().toUri().normalizeScheme()
    if (uri.scheme !in Web || uri.host.isNullOrEmpty()) return
    // In a task of its own: the page is not a screen of this app.
    val view = Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        startActivity(view)
    } catch (_: ActivityNotFoundException) {
        // No app shows web pages.
    } catch (_: SecurityException) {
        // The app that answers does not let others open it.
    }
}
