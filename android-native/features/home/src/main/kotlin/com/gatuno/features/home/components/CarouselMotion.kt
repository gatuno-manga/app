package com.gatuno.features.home.components

import android.accessibilityservice.AccessibilityServiceInfo
import android.content.Context
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityManager.AccessibilityServicesStateChangeListener
import androidx.compose.animation.core.EaseInOut
import androidx.compose.animation.core.tween
import androidx.compose.foundation.pager.PagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.first

/** How long a slide shows before the carousel advances (`HOME-C3`). */
internal const val ADVANCE_INTERVAL_MS = 8_000L

/** How long the advance takes. */
internal const val ADVANCE_DURATION_MS = 800

/** What moves the carousel now (`HOME-C4`). */
internal enum class CarouselMotion {
    /** The timer: it advances on its own. */
    Advancing,

    /** A finger is on it. */
    Held,

    /** Nothing: it is hidden, animations are off, focus is in it, or a screen reader or a switch is on. */
    Still,
}

/** What a person has on the carousel: a finger, in a drag or not, or the focus of a keyboard. */
internal class CarouselHold {
    var touched by mutableStateOf(false)
        private set

    var focused by mutableStateOf(false)
        private set

    /** Watches the focus, and the fingers without taking them from the pager, the page or a button. */
    fun watching(modifier: Modifier): Modifier =
        modifier.onFocusChanged { focused = it.hasFocus }.pointerInput(this) {
            awaitPointerEventScope {
                try {
                    follow()
                } finally {
                    touched = false
                }
            }
        }

    private suspend fun AwaitPointerEventScope.follow() {
        while (true) {
            touched = awaitPointerEvent(PointerEventPass.Initial).changes.any { it.pressed }
        }
    }
}

/** What moves the carousel, from [hold], the lifecycle of the screen and the system settings. */
@Composable
internal fun carouselMotion(hold: CarouselHold): CarouselMotion {
    // A hidden tab is CREATED, and so is a home under another screen or a cover.
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val shown = lifecycle == Lifecycle.State.RESUMED
    val still = !shown || hold.focused || animationsAreOff() || screenReaderIsOn() || switchIsOn()
    return when {
        hold.touched -> CarouselMotion.Held
        still -> CarouselMotion.Still
        else -> CarouselMotion.Advancing
    }
}

/**
 * The one owner of the carousel's timer (`HOME-G2`). A page change, a pause and a resume each
 * restart this effect, so the next advance is always a full interval away, and leaving the
 * composition ends it. An advance that a pause cut short is finished when the carousel is let go,
 * so it never rests between two slides.
 */
@Composable
internal fun CarouselTimer(
    pager: PagerState,
    motion: CarouselMotion,
) {
    LaunchedEffect(pager, motion, pager.settledPage, pager.pageCount) {
        when (motion) {
            CarouselMotion.Held -> Unit
            CarouselMotion.Still -> untilNotTaken { pager.settle() }
            CarouselMotion.Advancing -> pager.advance()
        }
    }
}

private suspend fun PagerState.advance() {
    while (true) {
        untilNotTaken {
            settle()
            delay(ADVANCE_INTERVAL_MS)
            val next = (currentPage + 1) % pageCount.coerceAtLeast(1)
            animateScrollToPage(next, animationSpec = tween(ADVANCE_DURATION_MS, easing = EaseInOut))
        }
    }
}

/** Waits for a fling to end, then lines the current slide up if it is not. */
private suspend fun PagerState.settle() {
    snapshotFlow { isScrollInProgress }.first { !it }
    if (currentPageOffsetFraction != 0f) animateScrollToPage(currentPage)
}

/**
 * Runs [scroll], and again from its start when a scroll of the person takes the pager from it. A
 * cancellation of the effect itself goes on.
 *
 * The pager refuses a scroll at once, without suspending, from the moment a finger lands. The new
 * try has to wait for a frame: the finger is handled, and this effect restarted for it, on the same
 * thread, so without the wait the tries would never end (#900).
 */
private suspend fun untilNotTaken(scroll: suspend () -> Unit) {
    while (true) {
        try {
            return scroll()
        } catch (_: CancellationException) {
            currentCoroutineContext().ensureActive()
        }
        withFrameNanos { }
    }
}

/** Whether the system removed animations: "Remove animations", or an animator duration scale of 0. */
@Composable
private fun animationsAreOff(): Boolean {
    val context = rememberCoroutineScope().coroutineContext
    return context[MotionDurationScale]?.scaleFactor == 0f
}

/** Whether a screen reader that explores by touch, such as TalkBack, is on. */
@Composable
private fun screenReaderIsOn(): Boolean {
    val manager = accessibilityManager()
    var on by remember(manager) { mutableStateOf(manager.isTouchExplorationEnabled) }
    DisposableEffect(manager) {
        val listener = AccessibilityManager.TouchExplorationStateChangeListener { on = it }
        manager.addTouchExplorationStateChangeListener(listener)
        on = manager.isTouchExplorationEnabled
        onDispose { manager.removeTouchExplorationStateChangeListener(listener) }
    }
    return on
}

/**
 * Whether a service that is driven by keys, such as Switch Access, is on. It moves a highlight of
 * its own, which the app is not told about, so the carousel cannot wait for it to come in.
 */
@Composable
private fun switchIsOn(): Boolean {
    val manager = accessibilityManager()
    val executor = LocalContext.current.mainExecutor
    var on by remember(manager) { mutableStateOf(manager.hasServiceDrivenByKeys()) }
    DisposableEffect(manager, executor) {
        // Also called when a service changes its flags while it runs.
        val listener = AccessibilityServicesStateChangeListener { on = it.hasServiceDrivenByKeys() }
        manager.addAccessibilityServicesStateChangeListener(executor, listener)
        on = manager.hasServiceDrivenByKeys()
        onDispose { manager.removeAccessibilityServicesStateChangeListener(listener) }
    }
    return on
}

private fun AccessibilityManager.hasServiceDrivenByKeys(): Boolean =
    getEnabledAccessibilityServiceList(AccessibilityServiceInfo.FEEDBACK_ALL_MASK)
        .orEmpty()
        .any { it.flags and AccessibilityServiceInfo.FLAG_REQUEST_FILTER_KEY_EVENTS != 0 }

@Composable
private fun accessibilityManager(): AccessibilityManager {
    val context = LocalContext.current
    return remember(context) { context.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager }
}
