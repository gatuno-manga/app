package com.gatuno.app.background

import android.app.Notification
import android.app.NotificationManager
import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.work.ListenableWorker
import androidx.work.ListenableWorker.Result
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.TestListenableWorkerBuilder
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueOutcome
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** The Worker of the downloads over a fake accessor and a scripted `Downloads`: it holds no logic. */
@RunWith(RobolectricTestRunner::class)
class DownloadsWorkerTest {
    private val start = FakeCoreStart()
    private val downloads = ScriptedDownloads()
    private val core = FakeCore().also { it.downloads = downloads }

    private fun worker(vararg tags: String): DownloadsWorker {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker = DownloadsWorker(appContext, workerParameters, start)
            }
        val context = ApplicationProvider.getApplicationContext<Context>()
        return TestListenableWorkerBuilder<DownloadsWorker>(
            context,
        ).setWorkerFactory(factory).setTags(tags.toList()).build()
    }

    @Test
    fun a_failed_init_is_retry_with_backoff_and_nothing_runs() =
        runTest {
            start.answer(CoreInit.Failed(InitException.StorageUnavailable()))

            assertEquals(Result.retry(), worker().doWork())
            assertEquals(emptyList<String>(), downloads.calls)
        }

    @Test
    fun a_drained_queue_ends_the_work_with_success_after_one_run() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.DRAINED)

            assertEquals(Result.success(), worker().doWork())
            assertEquals(listOf("runQueue"), downloads.calls)
        }

    @Test
    fun a_stopped_run_and_a_busy_run_end_with_success_and_no_restart() =
        runTest {
            start.answer(CoreInit.Ready(core))
            for (end in listOf(QueueEnd.STOPPED, QueueEnd.BUSY)) {
                val scripted = ScriptedDownloads()
                core.downloads = scripted
                scripted.finish(end)

                assertEquals("for $end", Result.success(), worker().doWork())
                assertEquals(listOf("runQueue"), scripted.calls)
            }
        }

    @Test
    fun a_run_the_session_changed_under_ends_when_whoever_is_there_now_has_nothing_to_run() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.SESSION_CHANGED)

            assertEquals(Result.success(), worker().doWork())
            assertEquals(listOf("runQueue"), downloads.calls)
        }

    @Test
    fun a_run_the_session_changed_under_is_followed_at_once_by_one_for_whoever_is_there_now() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.SESSION_CHANGED)
            downloads.afterRun = { scripted ->
                scripted.workNow = if (scripted.calls.count { it == "runQueue" } < 2) Work.PENDING else Work.IDLE
            }

            assertEquals(Result.success(), worker().doWork())
            assertEquals(listOf("runQueue", "runQueue"), downloads.calls)
        }

    /** The queue has downloaded chapters in both, and only the outcome of the run is told (#826). */
    @Test
    fun the_notification_left_is_the_outcome_of_the_run_and_none_after_an_empty_one() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val manager =
                ApplicationProvider.getApplicationContext<Context>().getSystemService(
                    NotificationManager::class.java,
                )
            val left = { shadowOf(manager).getNotification(DOWNLOADS_RESULT_NOTIFICATION_ID) }

            core.downloads = ScriptedDownloads(summary(done = 9u)).apply { finish(QueueEnd.DRAINED) }
            worker().doWork()
            assertNull(left())

            val outcome = QueueOutcome.Downloaded(chapters = 1u)
            core.downloads = ScriptedDownloads(summary(done = 9u)).apply { finish(QueueEnd.DRAINED, outcome) }
            worker().doWork()
            assertEquals("1 chapters downloaded", left()?.extras?.getString(Notification.EXTRA_TEXT))
        }

    /** No constraint says that a server is back, so only the backoff brings the work here again (#852). */
    @Test
    fun the_work_of_held_chapters_comes_back_while_they_wait_for_its_cause() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val causes =
                mapOf(HELD_WORK_NAME to Work.HELD_BY_CONNECTION, HELD_UNMETERED_WORK_NAME to Work.HELD_BY_NETWORK)
            for ((name, cause) in causes) {
                for (after in Work.entries - Work.PENDING) {
                    core.downloads = ScriptedDownloads(workNow = after).apply { finish(QueueEnd.DRAINED) }
                    val expected = if (after == cause) Result.retry() else Result.success()
                    assertEquals("$name with $after", expected, worker(name).doWork())
                }
            }
        }

    @Test
    fun the_work_of_held_chapters_comes_back_after_it_found_another_run_live() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.workNow = Work.PENDING
            downloads.finish(QueueEnd.BUSY)

            assertEquals(Result.retry(), worker(HELD_WORK_NAME).doWork())
        }

    @Test
    fun a_run_of_a_queue_that_ends_held_leaves_the_wait_to_the_work_of_held_chapters() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.workNow = Work.HELD_BY_CONNECTION
            downloads.finish(QueueEnd.DRAINED)

            assertEquals(Result.success(), worker().doWork())
        }

    @Test
    fun a_run_that_starts_no_held_chapter_shows_no_notification() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val shown = {
                val context = ApplicationProvider.getApplicationContext<Context>()
                shadowOf(context.getSystemService(NotificationManager::class.java)).size()
            }
            for ((summary, expected) in listOf(summary().withHeld(2u) to 0, summary(active = 1u).withHeld(2u) to 1)) {
                val scripted = ScriptedDownloads(summary, Work.HELD_BY_CONNECTION)
                core.downloads = scripted
                val work = async(start = CoroutineStart.UNDISPATCHED) { worker(HELD_WORK_NAME).doWork() }
                runCurrent()

                assertEquals(expected, shown())
                scripted.finish(QueueEnd.DRAINED)
                work.await()
            }
        }

    @Test
    fun a_cancelled_work_asks_rust_to_stop_the_run() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val work = async(start = CoroutineStart.UNDISPATCHED) { worker().doWork() }
            runCurrent()

            work.cancelAndJoin()

            assertEquals(listOf("runQueue", "stop"), downloads.calls)
        }

    @Test
    fun a_chapter_that_became_ready_as_the_run_returned_is_run_in_the_same_work() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.DRAINED)
            downloads.workNow = Work.PENDING
            downloads.afterRun = { scripted ->
                scripted.workNow = if (scripted.calls.count { it == "runQueue" } < 2) Work.PENDING else Work.IDLE
            }

            assertEquals(Result.success(), worker().doWork())
            assertEquals(listOf("runQueue", "runQueue"), downloads.calls)
        }

    @Test
    fun a_queue_that_keeps_refilling_is_handed_back_to_work_manager() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.DRAINED)
            downloads.afterRun = { it.workNow = Work.PENDING }

            assertEquals(Result.retry(), worker().doWork())
            assertEquals(4, downloads.calls.count { it == "runQueue" })
        }

    @Test
    fun a_work_watch_that_closes_before_it_emits_is_handed_back_to_work_manager() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finish(QueueEnd.DRAINED)
            downloads.closesWorkBeforeEmitting = true

            assertEquals(Result.retry(), worker().doWork())
            assertEquals(listOf("runQueue"), downloads.calls)
        }
}
