package com.gatuno.app.background

import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test

/** One unique work is enqueued when "queue has work" becomes true, and none while it is false. */
class DownloadsWatcherTest {
    private val start = FakeCoreStart()
    private val downloads = ScriptedDownloads()
    private var enqueued = 0
    private val applied = mutableListOf<DownloadsSchedule>()

    private fun watcher() =
        DownloadsWorkWatcher(start) {
            applied += it
            if (it == DownloadsSchedule.RUN_NOW) enqueued += 1
        }

    @Before
    fun setUp() {
        start.answer(CoreInit.Ready(FakeCore().also { it.downloads = downloads }))
    }

    @Test
    fun nothing_is_enqueued_while_the_queue_has_no_work() =
        runTest {
            downloads.workNow = Work.IDLE
            val watching = launchWatch()

            downloads.workListeners.single().value(Work.IDLE)

            assertEquals(0, enqueued)
            watching.cancel()
        }

    @Test
    fun the_work_is_enqueued_when_the_queue_gets_work_and_again_after_it_went_idle() =
        runTest {
            val watching = launchWatch()
            val listener = downloads.workListeners.single()

            listener.value(Work.PENDING)
            assertEquals(1, enqueued)

            listener.value(Work.IDLE)
            listener.value(Work.PENDING)
            assertEquals(2, enqueued)
            watching.cancel()
        }

    /** The queue went idle and got a chapter before the flow, which keeps the newest value alone, was read (#776). */
    @Test
    fun work_that_comes_back_before_the_idle_value_was_seen_is_enqueued_again() =
        runTest {
            val watching = launchWatch()
            val listener = downloads.workListeners.single()

            listener.value(Work.PENDING)
            listener.value(Work.PENDING)

            assertEquals(2, enqueued)
            watching.cancel()
        }

    @Test
    fun a_queue_that_has_work_at_start_is_enqueued_once() =
        runTest {
            downloads.workNow = Work.PENDING
            val watching = launchWatch()

            assertEquals(1, enqueued)
            watching.cancel()
        }

    @Test
    fun a_failed_init_enqueues_nothing_and_the_watch_ends() =
        runTest {
            val failing = FakeCoreStart().also { it.answer(CoreInit.Failed(InitException.StorageUnavailable())) }
            DownloadsWorkWatcher(failing) { enqueued += 1 }.watch()

            assertEquals(0, enqueued)
        }

    @Test
    fun held_chapters_wait_for_the_network_their_cause_needs_and_idle_cancels_the_wait() =
        runTest {
            val watching = launchWatch()
            val listener = downloads.workListeners.single()

            listener.value(Work.HELD_BY_CONNECTION)
            listener.value(Work.HELD_BY_NETWORK)
            listener.value(Work.PENDING)
            listener.value(Work.IDLE)

            assertEquals(
                listOf(
                    DownloadsSchedule.NOTHING,
                    DownloadsSchedule.WAIT_FOR_CONNECTION,
                    DownloadsSchedule.WAIT_FOR_UNMETERED,
                    DownloadsSchedule.RUN_NOW,
                    DownloadsSchedule.NOTHING,
                ),
                applied,
            )
            watching.cancel()
        }

    private fun TestScope.launchWatch(): Job =
        backgroundScope.launch(UnconfinedTestDispatcher(testScheduler)) { watcher().watch() }
}
