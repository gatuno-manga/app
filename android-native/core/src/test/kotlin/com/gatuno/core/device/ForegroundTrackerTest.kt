package com.gatuno.core.device

import com.gatuno.core.ffi.AppState
import org.junit.Assert.assertEquals
import org.junit.Test

class ForegroundTrackerTest {
    private val seen = mutableListOf<Pair<AppState, ULong>>()
    private var now = 0UL
    private val tracker =
        ForegroundTracker(clock = { now }, onChange = { state, at -> seen += state to at.value })

    @Test
    fun theFirstStartedActivityIsForegroundWithTheTimeItWasReadAt() {
        now = 100UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 100UL), seen)
    }

    @Test
    fun movingBetweenTwoActivitiesNeverReportsBackground() {
        now = 1UL
        tracker.activityStarted()
        now = 2UL
        tracker.activityStarted()
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
    }

    @Test
    fun theLastStoppedActivityIsBackgroundWithItsOwnTime() {
        tracker.activityStarted()
        now = 50UL
        tracker.activityStopped()
        assertEquals(AppState.BACKGROUND to 50UL, seen.last())
    }

    @Test
    fun aStopWithNothingStartedReportsNothing() {
        tracker.activityStopped()
        assertEquals(emptyList<Pair<AppState, ULong>>(), seen)
    }
}
