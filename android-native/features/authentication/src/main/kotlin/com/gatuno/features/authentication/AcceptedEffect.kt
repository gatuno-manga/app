package com.gatuno.features.authentication

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.compose.LocalLifecycleOwner

/**
 * Acts once on what the server accepted: the password manager is asked to save the typed values
 * (`AUTH-C7`), [onUse] marks the news as used, and [onAccept] leaves the screen.
 *
 * Compose also asks for a save when the last autofill field leaves the window, whatever the reason,
 * so a screen that goes away with nothing accepted cancels the autofill session first. It is told
 * by the pause of its back-stack entry, which comes before its fields go. Another app in front only
 * pauses the Activity: the fields stay, and so does the session. An Activity recreated after that
 * has no pause left to tell, so its destruction cancels too.
 */
@Composable
internal fun AcceptedEffect(
    accepted: Accepted?,
    onUse: () -> Unit,
    onAccept: (Acceptance) -> Unit,
) {
    val autofill = LocalAutofillManager.current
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
    CancelOnLeave { if (!saved) autofill?.cancel() }
}

/** Calls [onLeave] before the fields leave the window, unless only another app comes in front. */
@Composable
internal fun CancelOnLeave(onLeave: () -> Unit) {
    val activity = LocalContext.current.activity()
    val owner = LocalLifecycleOwner.current
    val leave by rememberUpdatedState(onLeave)
    DisposableEffect(owner) {
        val observer =
            LifecycleEventObserver { _, event ->
                val replaced = event == Lifecycle.Event.ON_PAUSE && !activity.keepsFields()
                if (replaced || event == Lifecycle.Event.ON_DESTROY) leave()
            }
        owner.lifecycle.addObserver(observer)
        onDispose { owner.lifecycle.removeObserver(observer) }
    }
}

/** Whether a pause is of the Activity as a whole, and not because the screen or the Activity is replaced. */
private fun Activity?.keepsFields(): Boolean {
    val resumed = (this as? LifecycleOwner)?.lifecycle?.currentState?.isAtLeast(Lifecycle.State.RESUMED) ?: true
    return !resumed && this?.isChangingConfigurations == false
}

internal tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }
