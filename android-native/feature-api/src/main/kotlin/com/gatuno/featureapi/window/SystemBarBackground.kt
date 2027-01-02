package com.gatuno.featureapi.window

import android.view.Window
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshots.SnapshotStateList
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.compose.LifecycleStartEffect
import java.util.WeakHashMap

/**
 * Tells the shell that the system bars lie on [color] and not on the background of the app theme,
 * so their icons are drawn to be seen on it (`DESIGN.md`, "Status bar icon brightness"). The shell
 * owns the window and applies it: a feature never touches the bars itself.
 *
 * It counts only while the screen is at least `STARTED`. A screen of a tab that is not shown, or
 * under the lock cover, stays composed at `CREATED` and decides nothing; without any such screen
 * the bars follow the app theme again. When two screens ask, as in a transition from one to the
 * other, the one that started last decides.
 *
 * Only for a screen that fills the window: a pane beside another one is not what is behind the bars.
 */
@Composable
fun SystemBarBackground(color: Color) = Claim(color, BarsClaimed.Both)

/**
 * [SystemBarBackground] for the status bar alone: a picture is behind it, while the navigation bar
 * still lies on the bottom bar of the shell or on the page.
 */
@Composable
fun StatusBarBackground(color: Color) = Claim(color, BarsClaimed.Status)

@Composable
private fun Claim(
    color: Color,
    bars: BarsClaimed,
) {
    val window = LocalContext.current.activity()?.window ?: return
    val claim = remember(bars) { SystemBarClaim(color, bars) }
    SideEffect { claim.color = color }
    LifecycleStartEffect(window, claim) {
        val claims = SystemBarBackgrounds.claims(window)
        claims += claim
        onStopOrDispose { claims -= claim }
    }
}

/**
 * The backgrounds asked for with [SystemBarBackground] and [StatusBarBackground], kept per window. The
 * shell reads them.
 */
@MainThread
object SystemBarBackgrounds {
    // A claim holds no window, so the map lets a window that is gone go.
    private val asked = WeakHashMap<Window, SnapshotStateList<SystemBarClaim>>()

    /**
     * What is behind the status bar of [window], or `null` when it is the background of the app theme.
     * It is snapshot state: a composition that reads it follows it.
     */
    fun of(window: Window): Color? = claims(window).lastOrNull()?.color

    /** What is behind the navigation bar of [window], as [of] says it for the status bar. */
    fun ofNavigation(window: Window): Color? = claims(window).lastOrNull { it.bars == BarsClaimed.Both }?.color

    internal fun claims(window: Window): SnapshotStateList<SystemBarClaim> =
        asked.getOrPut(window) { mutableStateListOf() }
}

/** The bars a screen asks for. */
internal enum class BarsClaimed { Both, Status }

/** One screen that asks. Its colour can change without the screen losing its turn. */
@Stable
internal class SystemBarClaim(
    first: Color,
    val bars: BarsClaimed,
) {
    var color by mutableStateOf(first)
}
