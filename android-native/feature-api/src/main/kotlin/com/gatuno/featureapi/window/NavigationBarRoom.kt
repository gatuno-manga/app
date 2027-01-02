package com.gatuno.featureapi.window

import android.view.Window
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleStartEffect
import java.util.WeakHashMap

/**
 * Takes the bottom bar of the shell off the window while the screen is at least `STARTED`, for a screen
 * that puts actions of its own there, as the selection of chapters does. The screen then takes the inset
 * of the gesture area itself. The rail of a wide window stays.
 */
@Composable
fun HideNavigationBar() {
    val window = LocalContext.current.activity()?.window ?: return
    val claim = remember { NavigationBarClaim() }
    LifecycleStartEffect(window, claim) {
        val claims = NavigationBarClaims.claims(window)
        claims += claim
        onStopOrDispose { claims -= claim }
    }
}

/** What [HideNavigationBar] asked for, kept per window. The shell reads it. */
@MainThread
object NavigationBarClaims {
    // A claim holds no window, so the map lets a window that is gone go.
    private val asked = WeakHashMap<Window, SnapshotStateList<NavigationBarClaim>>()

    /** Whether a screen of [window] has the bar off. It is snapshot state. */
    fun hidden(window: Window): Boolean = claims(window).isNotEmpty()

    internal fun claims(window: Window): SnapshotStateList<NavigationBarClaim> =
        asked.getOrPut(window) { mutableStateListOf() }
}

/** One screen that asks. */
internal class NavigationBarClaim
