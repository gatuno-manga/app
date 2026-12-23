package com.gatuno.core.device

import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Lifecycle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class ForegroundTrackerTest {
    private val seen = mutableListOf<Pair<AppState, ULong>>()
    private var now = 0UL
    private val tracker = ForegroundTracker(clock = { now })

    private fun attach() = tracker.attach { state, at -> seen += state to at.value }

    private fun lifecycle(
        state: AppState,
        at: ULong,
    ) = Lifecycle(state, ElapsedRealtime(at))

    @Test
    fun theFirstStartedActivityIsForegroundWithTheTimeItWasReadAt() {
        tracker.startValue()
        attach()
        now = 100UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 100UL), seen)
    }

    @Test
    fun movingBetweenTwoActivitiesNeverReportsBackground() {
        tracker.startValue()
        attach()
        now = 1UL
        tracker.activityStarted()
        now = 2UL
        tracker.activityStarted()
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
    }

    @Test
    fun theLastStoppedActivityIsBackgroundWithItsOwnTime() {
        attach()
        tracker.activityStarted()
        now = 50UL
        tracker.activityStopped()
        assertEquals(AppState.BACKGROUND to 50UL, seen.last())
    }

    @Test
    fun aStopWithNothingStartedReportsNothing() {
        tracker.startValue()
        attach()
        tracker.activityStopped()
        assertEquals(emptyList<Pair<AppState, ULong>>(), seen)
    }

    @Test
    fun withNoActivityStartedTheStartValueIsBackgroundSinceTheTrackerWasMade() {
        val made = ForegroundTracker(clock = { 7UL })
        assertEquals(lifecycle(AppState.BACKGROUND, 7UL), made.startValue())
    }

    @Test
    fun anActivityStartedBeforeCoreIsBuiltIsTheStartValueWithTheTimeItStartedAt() {
        now = 10UL
        tracker.activityStarted()
        now = 99UL
        assertEquals(lifecycle(AppState.FOREGROUND, 10UL), tracker.startValue())
    }

    @Test
    fun anActivityStartedBeforeTheAttachCountsSoItsStopIsBackground() {
        now = 10UL
        tracker.activityStarted()
        tracker.startValue()
        attach()
        now = 20UL
        tracker.activityStopped()
        // Core was built in the foreground, so the first thing it is told is the stop.
        assertEquals(listOf(AppState.BACKGROUND to 20UL), seen)
    }

    @Test
    fun aStartWhileCoreIsBeingBuiltIsReportedAtTheAttachWithTheTimeItHappenedAt() {
        tracker.startValue()
        now = 30UL
        tracker.activityStarted()
        now = 40UL
        attach()
        assertEquals(listOf(AppState.FOREGROUND to 30UL), seen)
        now = 50UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 30UL, AppState.BACKGROUND to 50UL), seen)
    }

    @Test
    fun aStartAndAStopWhileCoreIsBeingBuiltReportTheBackgroundTheyEndedIn() {
        tracker.startValue()
        now = 30UL
        tracker.activityStarted()
        now = 35UL
        tracker.activityStopped()
        attach()
        assertEquals(listOf(AppState.BACKGROUND to 35UL), seen)
    }

    @Test
    fun anAttachWithNoStartValueTakenReportsTheCurrentValue() {
        now = 5UL
        tracker.activityStarted()
        attach()
        assertEquals(listOf(AppState.FOREGROUND to 5UL), seen)
    }

    @Test
    fun theStartValueOfARetriedBuildIsTheOneTheAttachComparesWith() {
        tracker.startValue()
        now = 30UL
        tracker.activityStarted()
        // The first build failed; the Retry builds Core again from the value of that moment.
        assertEquals(lifecycle(AppState.FOREGROUND, 30UL), tracker.startValue())
        attach()
        assertEquals(emptyList<Pair<AppState, ULong>>(), seen)
    }

    @Test
    fun aSecondAttachFailsAndTheFirstKeepsGettingTheChanges() {
        tracker.startValue()
        attach()
        assertThrows(IllegalStateException::class.java) { tracker.attach { _, _ -> seen.clear() } }
        now = 3UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 3UL), seen)
    }
}
