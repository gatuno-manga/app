package com.gatuno.core.device

import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Lifecycle

/**
 * The app is in the foreground while at least one Activity is started, the process-lifecycle
 * reading that does not flap between two Activities of the app. Each change carries the elapsed
 * realtime [clock] reads when it happens, so "time away" does not depend on the wall clock.
 *
 * It counts from the moment the application class registers it, before any Activity starts,
 * and `Core` is built later (#652): an Activity waits for it behind the splash, already
 * started. So the tracker keeps the value itself until there is somebody to tell. `Core` is
 * built with [startValue], and [attach] hands over the object that takes each change from then
 * on, with the change that happened in between, if there was one.
 */
class ForegroundTracker(
    private val clock: () -> ULong,
) {
    private var started = 0
    private var lifecycle = Lifecycle(AppState.BACKGROUND, ElapsedRealtime(clock()))
    private var supplied: Lifecycle? = null
    private var onChange: ((AppState, ElapsedRealtime) -> Unit)? = null

    /** An Activity started. */
    @Synchronized
    fun activityStarted() {
        started += 1
        if (started == 1) change(AppState.FOREGROUND)
    }

    /** An Activity stopped. */
    @Synchronized
    fun activityStopped() {
        if (started == 0) return
        started -= 1
        if (started == 0) change(AppState.BACKGROUND)
    }

    /**
     * The value now, for the config record `Core` is built from. The tracker remembers that it
     * gave it, so [attach] does not report it a second time.
     */
    @Synchronized
    fun startValue(): Lifecycle = lifecycle.also { supplied = it }

    /**
     * From now on each change goes to [onChange], in the order it happened. The current value
     * goes at once when it is not the one [startValue] last gave: it changed while `Core` was
     * being built, or `Core` was built from other values.
     *
     * It is called once per process, by the code that built `Core`; a second call fails.
     */
    @Synchronized
    fun attach(onChange: (AppState, ElapsedRealtime) -> Unit) {
        check(this.onChange == null) { "The lifecycle is already supplied to a Device object" }
        this.onChange = onChange
        if (lifecycle != supplied) onChange(lifecycle.state, lifecycle.elapsed)
    }

    private fun change(state: AppState) {
        val changed = Lifecycle(state, ElapsedRealtime(clock()))
        lifecycle = changed
        onChange?.invoke(changed.state, changed.elapsed)
    }
}
