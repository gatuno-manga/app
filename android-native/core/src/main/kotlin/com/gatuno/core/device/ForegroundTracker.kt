package com.gatuno.core.device

import com.gatuno.core.ffi.AppState

/**
 * The app is in the foreground while at least one Activity is started, the process-lifecycle
 * reading that does not flap between two Activities of the app. Each change goes to [onChange]
 * with the elapsed realtime [clock] reads when it happens, so "time away" does not depend on
 * the wall clock.
 */
class ForegroundTracker(
    private val clock: () -> ULong,
    private val onChange: (AppState, ElapsedRealtime) -> Unit,
) {
    private var started = 0

    /** An Activity started. */
    @Synchronized
    fun activityStarted() {
        started += 1
        if (started == 1) onChange(AppState.FOREGROUND, ElapsedRealtime(clock()))
    }

    /** An Activity stopped. */
    @Synchronized
    fun activityStopped() {
        if (started == 0) return
        started -= 1
        if (started == 0) onChange(AppState.BACKGROUND, ElapsedRealtime(clock()))
    }
}
