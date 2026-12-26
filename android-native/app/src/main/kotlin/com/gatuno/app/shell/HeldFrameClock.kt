package com.gatuno.app.shell

import androidx.annotation.MainThread
import androidx.compose.runtime.MonotonicFrameClock
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first

/**
 * The frames of [frames], none of them while it is held. A composition over it changes nothing then:
 * neither what is composed nor an animation goes on. The window recomposer of Compose is no help here,
 * because it keeps composing while its Activity is stopped.
 *
 * A frame that was asked for before the hold and comes during it is not handed out either.
 */
@MainThread
internal class HeldFrameClock(
    private val frames: MonotonicFrameClock,
) : MonotonicFrameClock {
    private val held = MutableStateFlow(false)

    fun hold() {
        held.value = true
    }

    fun release() {
        held.value = false
    }

    override suspend fun <R> withFrameNanos(onFrame: (frameTimeNanos: Long) -> R): R {
        while (true) {
            held.first { !it }
            frames.withFrameNanos { time -> if (held.value) null else Frame(onFrame(time)) }?.let { return it.result }
        }
    }

    private class Frame<R>(
        val result: R,
    )
}
