package com.gatuno.features.reader

import androidx.compose.animation.core.animate
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculateCentroid
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlin.math.abs

/** A pinch released this close to 100% goes to 100% (`READ-C7`). */
private const val SNAP = 0.1f
private const val DOUBLE_TAP_ZOOM = 2f

/** The zooms of the reader, of which one runs at a time. */
internal class Zooming(
    private val scope: CoroutineScope,
    private val zoom: ImageZoom,
    private val state: () -> ImageReaderState,
) {
    private var running: Job? = null

    /** What the fingers of the pinch hold, and how many they are. */
    private var held: Pair<Int, Held>? = null

    fun stop() {
        running?.cancel()
        held = null
    }

    /** Between 100% and 200%, around [at] (`READ-C8`). */
    fun doubleTap(at: Offset) = to(if (abs(zoom.value - 1f) < SNAP) DOUBLE_TAP_ZOOM else 1f, at)

    /** What a released pinch snaps to. */
    fun released(at: Offset) {
        if (zoom.value != 1f && abs(zoom.value - 1f) <= SNAP) to(1f, at)
    }

    private fun to(
        target: Float,
        at: Offset,
    ) {
        stop()
        val point = state().hold(at) ?: return
        running =
            scope.launch {
                animate(zoom.value, target) { value, _ -> state().zoomTo(value, point, at) }
            }
    }

    fun pinch(step: PinchStep) {
        // A finger more or less moves the middle of them at once, which is no pan.
        val point = held?.takeIf { it.first == step.fingers }?.second ?: state().hold(step.from) ?: return
        held = step.fingers to point
        state().zoomTo(zoom.value * step.by, point, step.to)
    }
}

/** [fingers] fingers that were around [from] are around [to] now, and [by] times as far apart. */
internal data class PinchStep(
    val fingers: Int,
    val by: Float,
    val from: Offset,
    val to: Offset,
)

/**
 * Two fingers zoom and pan (`READ-C7`). It looks first and takes the events of the fingers from
 * the moment there are two until all are up, so that no scroll and no tap follows from a pinch.
 */
internal fun Modifier.pinchToZoom(zooming: Zooming): Modifier =
    pointerInput(zooming) {
        awaitEachGesture {
            awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            zooming.stop()
            pinch(zooming)?.let(zooming::released)
        }
    }

/** Follows a gesture to its end; answers where it pinched last, or null when it did not. */
private suspend fun AwaitPointerEventScope.pinch(zooming: Zooming): Offset? {
    var pinched: Offset? = null
    while (true) {
        val event = awaitPointerEvent(PointerEventPass.Initial)
        pinched = zooming.take(event, pinched)
        if (event.changes.none { it.pressed }) return pinched
    }
}

/**
 * Applies what two fingers did in [event] and answers where they are; with one finger, [before].
 * From the first pinch on, the events are taken.
 */
private fun Zooming.take(
    event: PointerEvent,
    before: Offset?,
): Offset? {
    var at = before
    val fingers = event.changes.count { it.pressed && it.previousPressed }
    if (fingers >= 2) {
        val from = event.calculateCentroid(useCurrent = false)
        val to = from + event.calculatePan()
        pinch(PinchStep(fingers, event.calculateZoom(), from, to))
        at = to
    }
    if (at != null) event.changes.forEach { it.consume() }
    return at
}
