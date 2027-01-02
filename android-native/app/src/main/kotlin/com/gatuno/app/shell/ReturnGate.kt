package com.gatuno.app.shell

import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.annotation.MainThread
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MonotonicFrameClock
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.AndroidUiDispatcher
import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.lifecycleScope
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.ffi.NavigationState
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.catch
import kotlinx.coroutines.launch
import androidx.lifecycle.Lifecycle as AndroidLifecycle

/**
 * Shows nothing of the app on a return until the core has said whether that return locks it (#431).
 *
 * The core handles a return on its own threads, so the Activity could draw first. While the lock is on:
 *
 * - When [activity] stops, its content and every window over it are hidden and the composition is held.
 *   A lock that turns out to be on only after that, because its value was still being stored, does the
 *   same then.
 * - When it starts, the return is what [lifecycle] answers then. The navigation state says which change
 *   its cover takes into account, in one value, so a state that is as of this return is the answer.
 * - The composition then goes on with that state, and only once it is applied the windows are shown:
 *   the app as it was left, or the lock cover, under which no screen and no window of one is left.
 *
 * Nothing here blocks. A core that does not answer within [ANSWER_MS] shows the lock cover, which any
 * later answer replaces. With the lock off nothing is hidden, held or waited for.
 */
@Stable
@MainThread
internal class ReturnGate(
    private val activity: ComponentActivity,
    private val lifecycle: () -> Lifecycle,
) {
    /** The last state the core told; the shell is drawn from it. */
    var navigation: NavigationState? by mutableStateOf(null)
        private set

    /** The core did not say in time whether the last return locks. */
    var waitedOut: Boolean by mutableStateOf(false)
        private set

    private var awaited: Lifecycle by mutableStateOf(lifecycle())
    private var openings by mutableIntStateOf(0)

    /** Whether the cover of [navigation] is the one of the last return. */
    val settled: Boolean get() = navigation?.coverBasis?.covers(awaited) == true

    /** Whether the app itself is shown: no lock cover, now or about to come. */
    val clear: Boolean get() = settled && navigation?.cover == Cover.CLEAR

    private val windows = HiddenWindows(activity)
    private val frames = HeldFrameClock(checkNotNull(AndroidUiDispatcher.Main[MonotonicFrameClock]))
    private var stage = Stage.Shown
    private var waiting: Job? = null

    /** What was on the screen when it was hidden: the app, or the lock cover. */
    private var clearBefore = false

    /** The Activity was on the screen and stopped. */
    private var left = false

    init {
        activity.lifecycle.addObserver(Visits())
    }

    /** Sets the content of the Activity in a composition that this gate can hold. */
    fun setContent(content: @Composable () -> Unit) {
        val decor = activity.window.decorView
        activity.setContent(decor.createLifecycleAwareWindowRecomposer(frames, activity.lifecycle), content)
    }

    /** Follows the navigation state until the caller is cancelled. */
    suspend fun follow(states: Flow<NavigationState>) =
        states.catch { refusal -> if (refusal !is ErrorCode) throw refusal }.collect(::tell)

    private fun tell(state: NavigationState) {
        navigation = state
        if (left && stage == Stage.Shown) holdBack()
        look()
    }

    /** Part of the content of [setContent], after what is drawn from this gate. */
    @Composable
    fun ShowWhenApplied() {
        val opening = openings
        SideEffect { if (opening == openings) applied() }
    }

    private fun applied() {
        if (stage != Stage.Opening) return
        stage = Stage.Shown
        // What was open over the cover is not open over the app, and the other way round.
        if (clear == clearBefore) windows.showAll() else windows.showContent()
    }

    private fun look() {
        if (settled) stopWaiting() else awaitAnswer()
        val started = activity.lifecycle.currentState.isAtLeast(AndroidLifecycle.State.STARTED)
        val answered = settled || waitedOut
        if (stage == Stage.Held && started && answered) open()
    }

    /** Hides what is on the screen until the next return is answered. With the lock off nothing is. */
    private fun holdBack() {
        val basis = navigation?.coverBasis
        if (basis == null || basis == CoverBasis.LockOff) return
        stage = Stage.Held
        frames.hold()
        windows.hide()
    }

    private fun open() {
        stage = Stage.Opening
        openings++
        frames.release()
    }

    private fun awaitAnswer() {
        if (navigation == null || waiting != null) return
        waiting =
            activity.lifecycleScope.launch {
                delay(ANSWER_MS)
                waitedOut = true
                look()
            }
    }

    private fun stopWaiting() {
        waiting?.cancel()
        waiting = null
        waitedOut = false
    }

    private enum class Stage {
        /** On the screen. */
        Shown,

        /** Hidden, with the composition as it was left. */
        Held,

        /** Hidden until the composition that goes on is applied. */
        Opening,
    }

    private inner class Visits : DefaultLifecycleObserver {
        override fun onStart(owner: LifecycleOwner) {
            left = false
            awaited = lifecycle()
            stopWaiting()
            if (stage == Stage.Held) windows.hide()
            look()
        }

        override fun onStop(owner: LifecycleOwner) {
            stopWaiting()
            left = true
            if (stage == Stage.Shown) clearBefore = clear
            holdBack()
        }
    }
}

/** Whether a cover on this basis takes [change] into account. */
private fun CoverBasis.covers(change: Lifecycle): Boolean =
    when (this) {
        CoverBasis.LockOff -> true
        CoverBasis.Unsettled -> false
        is CoverBasis.AsOf ->
            lifecycle.elapsed.value > change.elapsed.value ||
                (lifecycle.elapsed == change.elapsed && lifecycle.state == change.state)
    }

/** How long the core may take to say whether a return locks. It takes a few milliseconds. */
internal const val ANSWER_MS = 1_000L
