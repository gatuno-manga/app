package com.gatuno.features.home.components

import android.content.Context
import android.view.accessibility.AccessibilityManager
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
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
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

    /** Nothing: it is hidden, animations are off or a screen reader is on. */
    Still,
}

/** Whether a finger is on the carousel, in a drag or not. */
internal class CarouselTouch {
    var held by mutableStateOf(false)
        private set

    /** Watches the fingers without taking them from the pager, the page or a button. */
    fun watching(modifier: Modifier): Modifier =
        modifier.pointerInput(this) {
            awaitPointerEventScope {
                try {
                    follow()
                } finally {
                    held = false
                }
            }
        }

    private suspend fun AwaitPointerEventScope.follow() {
        while (true) {
            held = awaitPointerEvent(PointerEventPass.Initial).changes.any { it.pressed }
        }
    }
}

/** What moves the carousel, from [touch], the lifecycle of the screen and the system settings. */
@Composable
internal fun carouselMotion(touch: CarouselTouch): CarouselMotion {
    // A hidden tab is CREATED, and so is a home under another screen or a cover.
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val still = lifecycle != Lifecycle.State.RESUMED || animationsAreOff() || screenReaderIsOn()
    return when {
        touch.held -> CarouselMotion.Held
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
            CarouselMotion.Still -> unlessTaken { pager.settle() }
            CarouselMotion.Advancing -> pager.advance()
        }
    }
}

private suspend fun PagerState.advance() {
    while (true) {
        unlessTaken {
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
 * Runs [scroll] and ends quietly when a scroll of the person takes the pager from it. A
 * cancellation of the effect itself goes on.
 */
private suspend fun unlessTaken(scroll: suspend () -> Unit) {
    try {
        scroll()
    } catch (_: CancellationException) {
        currentCoroutineContext().ensureActive()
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
    val context = LocalContext.current
    val manager = remember(context) { context.getSystemService(Context.ACCESSIBILITY_SERVICE) as AccessibilityManager }
    var on by remember(manager) { mutableStateOf(manager.isTouchExplorationEnabled) }
    DisposableEffect(manager) {
        val listener = AccessibilityManager.TouchExplorationStateChangeListener { on = it }
        manager.addTouchExplorationStateChangeListener(listener)
        on = manager.isTouchExplorationEnabled
        onDispose { manager.removeTouchExplorationStateChangeListener(listener) }
    }
    return on
}
