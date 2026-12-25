package com.gatuno.features.authentication

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.net.toUri

/** What the MFA page hands to other apps. A test replaces it. */
interface OtherApps {
    /** Opens [link] in the app that handles it; false when there is none. */
    fun open(link: String): Boolean

    /** Opens the share sheet with [text] as plain text. */
    fun share(text: String)
}

@Composable
internal fun rememberOtherApps(): OtherApps {
    val context = LocalContext.current
    return remember(context) { IntentOtherApps(context) }
}

/** Over the intents of the system. [context] is the Activity, which the share sheet opens over. */
internal class IntentOtherApps(
    private val context: Context,
) : OtherApps {
    override fun open(link: String): Boolean {
        // In a task of its own: the authenticator is not a screen of this app.
        val view = Intent(Intent.ACTION_VIEW, link.toUri()).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return try {
            context.startActivity(view)
            true
        } catch (_: ActivityNotFoundException) {
            false
        } catch (_: SecurityException) {
            // The app that answers the link does not let others open it.
            false
        }
    }

    override fun share(text: String) {
        val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text)
        context.startActivity(Intent.createChooser(send, null))
    }
}
