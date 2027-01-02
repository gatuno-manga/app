package com.gatuno.featureapi.window

import android.view.Window
import android.view.WindowInsets
import android.view.WindowInsetsController
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalContext
import java.util.WeakHashMap

/**
 * Hides the status bar and the navigation bar while it is composed, for a screen that is all
 * content (the immersive reader of #232 and #472). A swipe from the edge shows them for a moment.
 * They come back when the last screen that hides them leaves.
 */
@Composable
fun HideSystemBars() {
    val window = LocalContext.current.activity()?.window
    DisposableEffect(window) {
        window?.let(HiddenSystemBars::hold)
        onDispose { window?.let(HiddenSystemBars::release) }
    }
}

/** The one owner of the visibility of the system bars, counted per window. */
@MainThread
object HiddenSystemBars {
    private val held = WeakHashMap<Window, Int>()

    /** Whether some screen of [window] hides the system bars now. */
    fun isHidden(window: Window): Boolean = (held[window] ?: 0) > 0

    internal fun hold(window: Window) {
        held[window] = (held[window] ?: 0) + 1
        window.insetsController?.let {
            it.systemBarsBehavior = WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            it.hide(WindowInsets.Type.systemBars())
        }
    }

    internal fun release(window: Window) {
        val left = (held[window] ?: 0) - 1
        if (left > 0) {
            held[window] = left
        } else {
            held.remove(window)
            window.insetsController?.show(WindowInsets.Type.systemBars())
        }
    }
}
