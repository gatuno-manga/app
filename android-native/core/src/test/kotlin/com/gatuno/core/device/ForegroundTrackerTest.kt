package com.gatuno.core.device

import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Lifecycle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class ForegroundTrackerTest {
    private val seen = mutableListOf<Pair<AppState, ULong>>()
    private var now = 0UL

    /** The checks the tracker asked to run after the pass of the main loop it was called in. */
    private val afterThisPass = ArrayDeque<() -> Unit>()
    private val tracker = ForegroundTracker(clock = { now }, afterThisPass = { afterThisPass += it })

    /** Attaches as the code that built `Core` from the value of this moment does. */
    private fun attach(builtWith: Lifecycle = tracker.current()) =
        tracker.attach(builtWith) { state, at -> seen += state to at.value }

    /** The pass of the main loop ends: what was asked to run after it runs now. */
    private fun endThePass() {
        while (afterThisPass.isNotEmpty()) afterThisPass.removeFirst()()
    }

    /** The system recreates a started Activity: its old instance stops, its new one starts. */
    private fun recreate() {
        tracker.activityStoppedForRecreation()
        tracker.activityStarted()
        endThePass()
    }

    private fun lifecycle(
        state: AppState,
        at: ULong,
    ) = Lifecycle(state, ElapsedRealtime(at))

    @Test
    fun theFirstStartedActivityIsForegroundWithTheTimeItWasReadAt() {
        attach()
        now = 100UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 100UL), seen)
    }

    @Test
    fun movingBetweenTwoActivitiesNeverReportsBackground() {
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
        attach()
        tracker.activityStopped()
        tracker.activityStoppedForRecreation()
        endThePass()
        assertEquals(emptyList<Pair<AppState, ULong>>(), seen)
        // The ignored stops left no debt: the next start counts.
        now = 4UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 4UL), seen)
    }

    @Test
    fun withNoActivityStartedTheValueIsBackgroundSinceTheTrackerWasMade() {
        val made = ForegroundTracker(clock = { 7UL }, afterThisPass = {})
        assertEquals(lifecycle(AppState.BACKGROUND, 7UL), made.current())
    }

    @Test
    fun anActivityStartedBeforeCoreIsBuiltIsTheStartValueWithTheTimeItStartedAt() {
        now = 10UL
        tracker.activityStarted()
        now = 99UL
        assertEquals(lifecycle(AppState.FOREGROUND, 10UL), tracker.current())
    }

    @Test
    fun anActivityStartedBeforeTheAttachCountsSoItsStopIsBackground() {
        now = 10UL
        tracker.activityStarted()
        attach()
        now = 20UL
        tracker.activityStopped()
        // Core was built in the foreground, so the first thing it is told is the stop.
        assertEquals(listOf(AppState.BACKGROUND to 20UL), seen)
    }

    @Test
    fun aStartWhileCoreIsBeingBuiltIsReportedAtTheAttachWithTheTimeItHappenedAt() {
        val builtWith = tracker.current()
        now = 30UL
        tracker.activityStarted()
        now = 40UL
        attach(builtWith)
        assertEquals(listOf(AppState.FOREGROUND to 30UL), seen)
        now = 50UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 30UL, AppState.BACKGROUND to 50UL), seen)
    }

    @Test
    fun aStartAndAStopWhileCoreIsBeingBuiltReportTheBackgroundTheyEndedIn() {
        val builtWith = tracker.current()
        now = 30UL
        tracker.activityStarted()
        now = 35UL
        tracker.activityStopped()
        attach(builtWith)
        assertEquals(listOf(AppState.BACKGROUND to 35UL), seen)
    }

    @Test
    fun readingTheValueAgainDoesNotChangeWhatTheAttachReports() {
        val builtWith = tracker.current()
        now = 30UL
        tracker.activityStarted()
        // Another reader, between the read Core was built from and the attach.
        tracker.current()
        attach(builtWith)
        assertEquals(listOf(AppState.FOREGROUND to 30UL), seen)
    }

    @Test
    fun aSecondAttachFailsAndTheFirstKeepsGettingTheChanges() {
        attach()
        assertThrows(IllegalStateException::class.java) { tracker.attach(tracker.current()) { _, _ -> seen.clear() } }
        now = 3UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 3UL), seen)
    }

    @Test
    fun anActivityRecreatedForAConfigurationChangeReportsNothing() {
        attach()
        now = 1UL
        tracker.activityStarted()
        now = 2UL
        recreate()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        assertEquals(lifecycle(AppState.FOREGROUND, 1UL), tracker.current())
    }

    @Test
    fun theStopOfARecreatedActivityIsBackgroundAndItsNextStartForeground() {
        attach()
        tracker.activityStarted()
        recreate()
        recreate()
        now = 8UL
        tracker.activityStopped()
        now = 9UL
        tracker.activityStarted()
        assertEquals(listOf(AppState.FOREGROUND to 0UL, AppState.BACKGROUND to 8UL, AppState.FOREGROUND to 9UL), seen)
    }

    @Test
    fun anActivityRecreatedWhileCoreIsBeingBuiltLeavesTheValueCoreWasBuiltWith() {
        now = 1UL
        tracker.activityStarted()
        val builtWith = tracker.current()
        now = 2UL
        recreate()
        attach(builtWith)
        assertEquals(emptyList<Pair<AppState, ULong>>(), seen)
    }

    @Test
    fun anActivityRecreatedWhileItWasStoppedCountsWhenItsNewInstanceStarts() {
        attach()
        now = 1UL
        tracker.activityStarted()
        now = 2UL
        tracker.activityStopped()
        // It is destroyed for the configuration change with no stop, since it was stopped
        // already; the new instance starts when the user comes back.
        endThePass()
        now = 3UL
        tracker.activityStarted()
        assertEquals(
            listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 2UL, AppState.FOREGROUND to 3UL),
            seen,
        )
    }

    @Test
    fun twoStartedActivitiesRecreatedOneAfterTheOtherReportNothing() {
        attach()
        now = 1UL
        tracker.activityStarted()
        tracker.activityStarted()
        now = 2UL
        recreate()
        recreate()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        now = 3UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        now = 4UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 4UL), seen)
    }

    @Test
    fun twoStartedActivitiesStoppedForOneConfigurationChangeBeforeEitherStartsReportNothing() {
        attach()
        now = 1UL
        tracker.activityStarted()
        tracker.activityStarted()
        tracker.activityStoppedForRecreation()
        tracker.activityStoppedForRecreation()
        tracker.activityStarted()
        tracker.activityStarted()
        endThePass()
        now = 5UL
        tracker.activityStopped()
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 5UL), seen)
    }

    @Test
    fun aRecreationThatNeverComesBackIsBackgroundWithTheTimeOfItsStop() {
        attach()
        now = 1UL
        tracker.activityStarted()
        now = 2UL
        // The task was finished: the old instance stopped and no new one starts.
        tracker.activityStoppedForRecreation()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        now = 3UL
        endThePass()
        assertEquals(listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 2UL), seen)
        // The count is right again: the next Activity is a new foreground.
        now = 6UL
        tracker.activityStarted()
        assertEquals(AppState.FOREGROUND to 6UL, seen.last())
    }

    @Test
    fun anotherActivityThatStartsInPlaceOfALostRecreationKeepsTheForegroundAndTheCount() {
        attach()
        now = 1UL
        tracker.activityStarted()
        // The recreated instance never starts, and another Activity starts in the same pass.
        tracker.activityStoppedForRecreation()
        tracker.activityStarted()
        endThePass()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        now = 7UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 7UL), seen)
    }

    @Test
    fun ofTwoActivitiesTheOneWhoseRecreationIsLostStopsAndTheOtherKeepsTheForeground() {
        attach()
        now = 1UL
        tracker.activityStarted()
        tracker.activityStarted()
        tracker.activityStoppedForRecreation()
        endThePass()
        assertEquals(listOf(AppState.FOREGROUND to 1UL), seen)
        now = 9UL
        tracker.activityStopped()
        assertEquals(listOf(AppState.FOREGROUND to 1UL, AppState.BACKGROUND to 9UL), seen)
    }
}
