package com.gatuno.features.authentication

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.compose.LifecycleEventEffect

/**
 * Acts once on what the server accepted: the password manager is asked to save the typed values
 * (`AUTH-C7`), [onUse] marks the news as used, and [onAccept] leaves the screen.
 *
 * Compose also asks for a save when the last autofill field leaves the window, whatever the reason,
 * so a screen that goes away with nothing accepted cancels the autofill session first. It is told
 * by the pause of its back-stack entry, which comes before its fields go. Another app in front only
 * pauses the Activity: the fields stay, and so does the session.
 */
@Composable
internal fun AcceptedEffect(
    accepted: Accepted?,
    onUse: () -> Unit,
    onAccept: (Acceptance) -> Unit,
) {
    val autofill = LocalAutofillManager.current
    val activity = LocalContext.current.activity()
    val act by rememberUpdatedState(onAccept)
    val mark by rememberUpdatedState(onUse)
    var saved by remember { mutableStateOf(false) }
    LaunchedEffect(accepted) {
        if (accepted == null) return@LaunchedEffect
        // Before the navigation: the fields are gone after it.
        saved = true
        autofill?.commit()
        mark()
        act(accepted.what)
    }
    LifecycleEventEffect(Lifecycle.Event.ON_PAUSE) {
        if (!saved && !activity.keepsFields()) autofill?.cancel()
    }
}

/** Whether a pause is of the Activity as a whole, and not because the screen or the Activity is replaced. */
private fun Activity?.keepsFields(): Boolean {
    val resumed = (this as? LifecycleOwner)?.lifecycle?.currentState?.isAtLeast(Lifecycle.State.RESUMED) ?: true
    return !resumed && this?.isChangingConfigurations == false
}

private tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }
