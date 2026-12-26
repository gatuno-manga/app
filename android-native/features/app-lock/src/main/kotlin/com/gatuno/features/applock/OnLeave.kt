package com.gatuno.features.applock

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleStartEffect

/**
 * Calls [onLeave] when the page is not shown any more, so a prompt it asked for no longer changes the
 * lock: another page or the lock cover is over it, another tab is chosen, or the app is left. A page of
 * a hidden tab stays composed and is only stopped, so its lifecycle says it and not its disposal. The
 * prompt of the system does not stop the page, and a rotation keeps it.
 */
@Composable
internal fun OnLeave(onLeave: () -> Unit) {
    val activity = LocalContext.current.activity()
    val leave by rememberUpdatedState(onLeave)
    LifecycleStartEffect(activity) {
        onStopOrDispose {
            if (activity?.isChangingConfigurations != true) leave()
        }
    }
}

private tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }
