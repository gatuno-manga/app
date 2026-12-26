package com.gatuno.features.applock

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalContext

/**
 * Calls [onLeave] when another page or tab takes the place of this one, so a prompt that is still open
 * no longer changes the lock. A rotation keeps the page.
 */
@Composable
internal fun OnLeave(onLeave: () -> Unit) {
    val activity = LocalContext.current.activity()
    val leave by rememberUpdatedState(onLeave)
    DisposableEffect(activity) {
        onDispose {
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
