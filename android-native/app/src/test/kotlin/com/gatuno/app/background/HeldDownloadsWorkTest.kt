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
 * cause needs, kept with its backoff while the cause stays.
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

    @Test
    fun a_work_in_its_backoff_is_left_alone_when_the_queue_goes_on_and_is_held_again() =
        runTest {
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)
            ends += ListenableWorker.Result.retry()
            meetConstraints(live(HELD_WORK_NAME).single())
            val retried = awaitHeld { it.state == WorkInfo.State.ENQUEUED && it.runAttemptCount == 1 }

            applyDownloadsSchedule(context, DownloadsSchedule.RUN_NOW)
            applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)

            val kept = live(HELD_WORK_NAME).single()
            assertEquals(retried.id to 1, kept.id to kept.runAttemptCount)
        }

    /** A run of hours must not leave the hold that follows it waiting for hours too (#864). */
    @Test
    fun a_work_that_only_finds_another_run_live_waits_again_with_its_backoff_not_grown() =
        runTest {
            for (left in listOf(Work.PENDING, Work.HELD_BY_CONNECTION)) {
                val downloads = ScriptedDownloads(workNow = left).apply { finish(QueueEnd.BUSY) }
                val core = FakeCore().also { it.downloads = downloads }
                start = FakeCoreStart().also { it.answer(CoreInit.Ready(core)) }
                applyDownloadsSchedule(context, DownloadsSchedule.WAIT_FOR_CONNECTION)

                repeat(3) {
                    val before = live(HELD_WORK_NAME).single()
                    meetConstraints(before)
                    requireNotNull(WorkManagerTestInitHelper.getTestDriver(context)).setInitialDelayMet(before.id)
                    val next = awaitHeld { it.id != before.id && it.state == WorkInfo.State.ENQUEUED }

                    assertEquals(0, next.runAttemptCount)
                    assertEquals(TimeUnit.SECONDS.toMillis(HELD_AFTER_BUSY_SECONDS), next.initialDelayMillis)
                    assertEquals(NetworkType.CONNECTED, next.constraints.requiredNetworkType)
                }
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
