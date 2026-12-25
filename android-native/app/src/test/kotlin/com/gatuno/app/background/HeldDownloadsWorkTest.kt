package com.gatuno.app.background

import android.content.Context
import android.util.Log
import androidx.test.core.app.ApplicationProvider
import androidx.work.Configuration
import androidx.work.CoroutineWorker
import androidx.work.ListenableWorker
import androidx.work.NetworkType
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.SynchronousExecutor
import androidx.work.testing.WorkManagerTestInitHelper
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.concurrent.TimeUnit

/**
 * The works of a queue whose chapters are all held (#852): one for each cause, with the network the
 * cause needs, and one behind the other with a longer wait while the cause stays.
 */
@RunWith(RobolectricTestRunner::class)
class HeldDownloadsWorkTest {
    private val context: Context = ApplicationProvider.getApplicationContext()

    /** What each run of a work ends with, in order; a run with none left waits. */
    private val ends = ArrayDeque<ListenableWorker.Result>()

    /** The accessor of the real Worker, once a test wants that one instead. */
    private var start: FakeCoreStart? = null

    @Before
    fun setUp() {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker =
                    start?.let { DownloadsWorker(appContext, workerParameters, it) }
                        ?: scripted(appContext, workerParameters)

                private fun scripted(
                    appContext: Context,
                    workerParameters: WorkerParameters,
                ): ListenableWorker =
                    object : CoroutineWorker(appContext, workerParameters) {
                        override suspend fun doWork(): Result =
                            ends.removeFirstOrNull() ?: CompletableDeferred<Result>().await()
                    }
            }
        val configuration =
            Configuration
                .Builder()
                .setMinimumLoggingLevel(Log.ERROR)
                .setExecutor(SynchronousExecutor())
                .setWorkerFactory(factory)
                .build()
        WorkManagerTestInitHelper.initializeTestWorkManager(context, configuration)
    }

    private fun live(name: String): List<WorkInfo> =
        WorkManager
            .getInstance(context)
            .getWorkInfosForUniqueWork(name)
            .get()
            .filter { !it.state.isFinished }

    /** The network each cause waits for now. */
    private fun waits(): Map<String, List<NetworkType>> =
        listOf(HELD_WORK_NAME, HELD_UNMETERED_WORK_NAME).associateWith { name ->
            live(name).map { it.constraints.requiredNetworkType }
        }

    private fun meetConstraints(work: WorkInfo) =
        requireNotNull(WorkManagerTestInitHelper.getTestDriver(context)).setAllConstraintsMet(work.id)

    /** The system starts the held work, which runs until the test ends. */
    private suspend fun runHeld() {
        meetConstraints(live(HELD_WORK_NAME).single())
        awaitHeld { it.state == WorkInfo.State.RUNNING }
    }

    private suspend fun awaitHeld(isReached: (WorkInfo) -> Boolean): WorkInfo =
        WorkManager
            .getInstance(context)
            .getWorkInfosForUniqueWorkFlow(HELD_WORK_NAME)
            .mapNotNull { works -> works.singleOrNull { !it.state.isFinished }?.takeIf(isReached) }
            .first()

    @Test
    fun each_cause_has_the_network_it_needs_and_only_the_cause_now_waits() =
        runTest {
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)
            val server = mapOf(HELD_WORK_NAME to listOf(NetworkType.CONNECTED), HELD_UNMETERED_WORK_NAME to emptyList())
            assertEquals(server, waits())

            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_UNMETERED)
            val rule = mapOf(HELD_WORK_NAME to emptyList(), HELD_UNMETERED_WORK_NAME to listOf(NetworkType.UNMETERED))
            assertEquals(rule, waits())

            applyDownloadsSchedule(context, DownloadsSchedule.NOTHING)
            assertEquals(emptyList<NetworkType>(), waits().values.flatten())
        }

    /** The real Worker over a queue that asks for [left] after a run that ended with [end]. */
    private fun useWorker(
        end: QueueEnd,
        left: Work,
    ): ScriptedDownloads {
        val downloads = ScriptedDownloads(workNow = left).apply { finish(end) }
        val core = FakeCore().also { it.downloads = downloads }
        start = FakeCoreStart().also { it.answer(CoreInit.Ready(core)) }
        return downloads
    }

    /** The system runs the work under [name] that waits, once its wait is over; the one that waits after it. */
    private suspend fun runWaiting(name: String): WorkInfo? {
        val before = live(name).single()
        meetConstraints(before)
        requireNotNull(WorkManagerTestInitHelper.getTestDriver(context)).setInitialDelayMet(before.id)
        WorkManager.getInstance(context).getWorkInfoByIdFlow(before.id).first { it?.state?.isFinished == true }
        return live(name).singleOrNull()
    }

    private fun WorkInfo.waitSeconds() = TimeUnit.MILLISECONDS.toSeconds(initialDelayMillis)

    /** No constraint says that a server is back, so a work that waits longer each time asks again (#852). */
    @Test
    fun the_work_of_held_chapters_comes_back_as_a_new_one_that_waits_twice_as_long() =
        runTest {
            val causes =
                mapOf(
                    DownloadsSchedule.WAIT_FOR_CONNECTION to (HELD_WORK_NAME to Work.HELD_BY_CONNECTION),
                    DownloadsSchedule.WAIT_FOR_UNMETERED to (HELD_UNMETERED_WORK_NAME to Work.HELD_BY_NETWORK),
                )
            for ((schedule, held) in causes) {
                val (name, cause) = held
                useWorker(QueueEnd.DRAINED, cause)
                applyDownloadsSchedule(context, schedule)
                val first = live(name).single()

                val next = List(3) { requireNotNull(runWaiting(name)) }

                assertEquals(listOf(0L, 30L, 60L, 120L), (listOf(first) + next).map { it.waitSeconds() })
                // A retried work keeps its id, and WorkManager can cancel its only job for good (#864).
                assertEquals(4, (listOf(first) + next).map { it.id }.toSet().size)
                assertEquals(setOf(0), next.map { it.runAttemptCount }.toSet())
                assertEquals(setOf(first.constraints), next.map { it.constraints }.toSet())
            }
        }

    @Test
    fun the_wait_of_held_chapters_grows_to_five_hours() {
        assertEquals(
            listOf(0L, 30L, 60L, 15_360L, 18_000L, 18_000L),
            listOf(0, 1, 2, 10, 11, 500).map(::heldWaitSeconds),
        )
    }

    @Test
    fun a_work_whose_chapters_wait_for_nothing_or_for_another_cause_does_not_come_back() =
        runTest {
            for (left in listOf(Work.IDLE, Work.HELD_BY_NETWORK)) {
                useWorker(QueueEnd.DRAINED, left)
                applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)

                assertEquals(null, runWaiting(HELD_WORK_NAME))
            }
        }

    @Test
    fun a_work_that_waits_is_left_alone_when_the_queue_goes_on_and_is_held_again() =
        runTest {
            useWorker(QueueEnd.DRAINED, Work.HELD_BY_CONNECTION)
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)
            val waiting = requireNotNull(runWaiting(HELD_WORK_NAME))
            useWorker(QueueEnd.DRAINED, Work.IDLE)

            applyDownloadsSchedule(context, DownloadsSchedule.RUN_NOW)
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)

            assertEquals(waiting.id, live(HELD_WORK_NAME).single().id)
        }

    /** A run of hours must not leave the hold that follows it waiting for hours too (#864). */
    @Test
    fun a_work_that_only_finds_another_run_live_waits_again_and_not_longer() =
        runTest {
            for (left in listOf(Work.PENDING, Work.HELD_BY_CONNECTION)) {
                val downloads = useWorker(QueueEnd.BUSY, left)
                applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)

                val next = List(3) { requireNotNull(runWaiting(HELD_WORK_NAME)) }

                assertEquals(listOf(30L, 30L, 30L), next.map { it.waitSeconds() })
                assertEquals(3, downloads.calls.count { it == "runQueue" })
                applyDownloadsSchedule(context, DownloadsSchedule.NOTHING)
            }
        }

    @Test
    fun behind_a_work_that_runs_one_more_waits_and_never_two() =
        runTest {
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)
            runHeld()

            repeat(3) { applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION) }

            val states = live(HELD_WORK_NAME).map { it.state }.toSet()
            assertEquals(2, live(HELD_WORK_NAME).size)
            assertEquals(setOf(WorkInfo.State.RUNNING, WorkInfo.State.BLOCKED), states)
            // The next of the tries of the one that runs, and not a first one, which would run at once.
            val behind = live(HELD_WORK_NAME).single { it.state == WorkInfo.State.BLOCKED }
            assertEquals(30L, behind.waitSeconds())
        }

    @Test
    fun a_queue_with_nothing_left_does_not_cancel_the_work_that_runs() =
        runTest {
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)
            runHeld()

            applyDownloadsSchedule(context, DownloadsSchedule.NOTHING)

            assertEquals(WorkInfo.State.RUNNING, live(HELD_WORK_NAME).single().state)
        }
}
