package com.gatuno.featureapi.window

import android.app.Activity
import android.content.Context
import android.content.ContextWrapper
import android.view.Window
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.platform.LocalContext
import java.util.WeakHashMap

/**
 * Keeps what the window shows out of screenshots, recordings and the thumbnail of the recent apps
 * while it is composed. Every tab stays composed, so several screens can ask for it at once: the
 * window is secure until the last of them leaves.
 */
@Composable
fun SecureWindow() {
    val window = LocalContext.current.activity()?.window
    DisposableEffect(window) {
        val hold = window?.let(SecureWindows::hold)
        onDispose { hold?.release() }
    }
}

/**
 * The one owner of `FLAG_SECURE`, counted per window. Whoever needs the flag holds it here and does
 * not set it itself: code that clears the flag on its own would uncover the screens that hold it. A
 * flag that was set outside of this before the first hold stays when the last one is released.
 */
@MainThread
object SecureWindows {
    private val held = WeakHashMap<Window, Holds>()

    /** Makes [window] secure until the answer, and that of every other hold on it, is released. */
    fun hold(window: Window): SecureHold {
        val holds = held.getOrPut(window) { Holds(foreign = window.isSecure()) }
        holds.count++
        window.addFlags(FLAG_SECURE)
        return SecureHold { release(window, holds) }
    }

    private fun release(
        window: Window,
        holds: Holds,
    ) {
        holds.count--
        if (holds.count > 0) return
        held.remove(window)
        if (!holds.foreign) window.clearFlags(FLAG_SECURE)
    }

    /** It holds no window, so the map lets a window that is gone go. */
    private class Holds(
        val foreign: Boolean,
    ) {
        var count = 0
    }
}

/** One hold of [SecureWindows]. */
@MainThread
class SecureHold internal constructor(
    private var onRelease: (() -> Unit)?,
) {
    /** Gives the hold back. A second call does nothing. */
    fun release() {
        onRelease?.invoke()
        onRelease = null
    }
}

private fun Window.isSecure(): Boolean = attributes.flags and FLAG_SECURE != 0

/** The Activity this context belongs to, or null for one of the application. */
tailrec fun Context.activity(): Activity? =
    when (this) {
        is Activity -> this
        is ContextWrapper -> baseContext.activity()
        else -> null
    }
