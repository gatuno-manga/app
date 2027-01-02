package com.gatuno.features.reader

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.core.net.toUri
import com.gatuno.core.ids.LinkTarget

/**
 * Opens [target] in whatever app takes it. Only `http` and `https` are started, and with no app to
 * open it nothing happens.
 */
internal fun openLink(
    context: Context,
    target: LinkTarget,
) {
    val uri = target.value.toUri()
    if (uri.scheme?.lowercase() !in setOf("http", "https")) return
    val view = Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    try {
        context.startActivity(view)
    } catch (_: ActivityNotFoundException) {
        // No browser: the reader stays.
    } catch (_: SecurityException) {
        // An app that takes the address and refuses this one: the same.
    }
}
