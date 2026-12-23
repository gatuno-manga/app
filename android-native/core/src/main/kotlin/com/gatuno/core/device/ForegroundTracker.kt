package com.gatuno.core.device

import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Lifecycle

/**
 * The app is in the foreground while at least one Activity is started. Each change carries the
 * elapsed realtime [clock] reads when it happens, so "time away" does not depend on the wall
 * clock.
 *
 * Two things do not change the value, although Activities stop and start:
 *
 * - A move between two Activities of the app: the new one starts before the old one stops.
 * - An Activity the system recreates for a configuration change (a rotation, the dark theme, a
 *   font size, a locale, a new window size). Its old instance stops and its new one starts a
 *   moment later, in the same pass of the main loop. The stop is held back, not counted, and
 *   the next start takes its place. A held stop whose start never comes (the new instance
 *   finished before it started) is counted by the check [afterThisPass] runs, with the time
 *   the stop happened at. So the count is never wrong for longer than that pass.
 *
 * An Activity recreated while it was already stopped is no such pair: its stop was counted
 * when it happened, and the start of the new instance counts as any start.
 *
 * It counts from the moment the application class registers it, before any Activity starts,
 * and `Core` is built later (#652): an Activity waits for it behind the splash, already
 * started. So the tracker keeps the value itself until there is somebody to tell. `Core` is
 * built with [current], and [attach] hands over the object that takes each change from then
 * on, with the change that happened in between, if there was one.
 *
 * [afterThisPass] runs its argument once the events being handled now are done: on a device,
 * a post to the main looper, where every Activity callback runs.
 */
class ForegroundTracker(
    private val clock: () -> ULong,
    private val afterThisPass: (() -> Unit) -> Unit,
) {
    private var started = 0
    private var heldStops = 0
    private var lastHeldAt = ElapsedRealtime(0UL)
    private var lifecycle = Lifecycle(AppState.BACKGROUND, ElapsedRealtime(clock()))
    private var onChange: ((AppState, ElapsedRealtime) -> Unit)? = null

    /** An Activity started. It takes the place of a held stop when there is one. */
    @Synchronized
    fun activityStarted() {
        if (heldStops > 0) {
            heldStops -= 1
            return
        }
        started += 1
        if (started == 1) change(AppState.FOREGROUND, ElapsedRealtime(clock()))
    }

    /** An Activity stopped, and no configuration change is why. */
    @Synchronized
    fun activityStopped() {
        // A stop that no start stands behind is ignored; a held stop already stands for one.
        if (started == heldStops) return
        stop(ElapsedRealtime(clock()))
    }

    /**
     * An Activity stopped because the system recreates it for a configuration change, as
     * `Activity.isChangingConfigurations` says in that callback. The stop is held back for the
     * start of the recreated instance.
     */
    @Synchronized
    fun activityStoppedForRecreation() {
        if (started == heldStops) return
        heldStops += 1
        lastHeldAt = ElapsedRealtime(clock())
        afterThisPass(::countHeldStops)
    }

    /** The value now, for the config record `Core` is built from. */
    @Synchronized
    fun current(): Lifecycle = lifecycle

    /**
     * From now on each change goes to [onChange], in the order it happened. The current value
     * goes at once when it is not [builtWith], the value `Core` was built from: it changed
     * while `Core` was being built.
     *
     * It is called once per process, by the code that built `Core`; a second call fails and
     * changes nothing.
     */
    @Synchronized
    fun attach(
        builtWith: Lifecycle,
        onChange: (AppState, ElapsedRealtime) -> Unit,
    ) {
        check(this.onChange == null) { "The lifecycle is already supplied to a Device object" }
        this.onChange = onChange
        if (lifecycle != builtWith) onChange(lifecycle.state, lifecycle.elapsed)
    }

    /** The recreated instances that were going to start have not: their stops count now. */
    @Synchronized
    private fun countHeldStops() {
        val held = heldStops
        heldStops = 0
        repeat(held) { stop(lastHeldAt) }
    }

    private fun stop(at: ElapsedRealtime) {
        started -= 1
        if (started == 0) change(AppState.BACKGROUND, at)
    }

    private fun change(
        state: AppState,
        at: ElapsedRealtime,
    ) {
        lifecycle = Lifecycle(state, at)
        onChange?.invoke(state, at)
    }
}
