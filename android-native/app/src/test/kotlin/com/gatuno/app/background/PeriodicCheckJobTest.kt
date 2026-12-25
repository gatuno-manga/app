package com.gatuno.app.background

import android.annotation.SuppressLint
import android.content.Context
import android.os.Looper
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
import androidx.work.impl.Scheduler
import androidx.work.impl.StartStopToken
import androidx.work.impl.WorkDatabase
import androidx.work.impl.WorkManagerImpl
import androidx.work.impl.model.WorkGenerationalId
import androidx.work.impl.model.WorkSpec
import androidx.work.testing.SynchronousExecutor
import com.gatuno.core.ffi.PeriodicCheck
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import java.util.concurrent.TimeUnit

/**
 * The jobs of the system, as the `SystemJobScheduler` of WorkManager makes and cancels them: one for each
 * work, with the time from which the system may start it.
 */
@SuppressLint("RestrictedApi")
private class SystemJobs : Scheduler {
    val jobs = mutableMapOf<String, Long>()

    override fun schedule(vararg workSpecs: WorkSpec) = workSpecs.forEach { jobs[it.id] = it.calculateNextRunTime() }

    override fun cancel(workSpecId: String) {
        jobs -= workSpecId
    }

    override fun hasLimitedSchedulingSlots() = true
}

/**
 * The periodic check and its job (#888). The test driver of WorkManager does not tell which work has a job,
 * so this is the WorkManager of the app over [SystemJobs], with a clock the test moves. The main looper runs
 * only when a test says so, which is what puts another work between the end of a check and what WorkManager
 * does after it.
 */
@SuppressLint("RestrictedApi")
@RunWith(RobolectricTestRunner::class)
class PeriodicCheckJobTest {
    private val context: Context = ApplicationProvider.getApplicationContext()
    private val mainLooper = shadowOf(Looper.getMainLooper())
    private val system = SystemJobs()
    private var now = TimeUnit.DAYS.toMillis(20_000)
    private lateinit var manager: WorkManagerImpl

    /** What a check ends with. */
    private var end = CompletableDeferred<ListenableWorker.Result>(ListenableWorker.Result.success())

    @Before
    fun setUp() {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker =
                    object : CoroutineWorker(appContext, workerParameters) {
                        override suspend fun doWork(): Result = end.await()
                    }
            }
        val executor = SynchronousExecutor()
        val configuration =
            Configuration
                .Builder()
                .setMinimumLoggingLevel(Log.ERROR)
                .setExecutor(executor)
                .setTaskExecutor(executor)
                .setClock { now }
                .setWorkerFactory(factory)
                .build()
        manager =
            WorkManagerImpl(
                context,
                configuration,
                workDatabase = WorkDatabase.create(context, executor, configuration.clock, true),
                schedulersCreator = { _, _, _, _, _, _ -> listOf(system) },
            )
        WorkManagerImpl.setDelegate(manager)
    }

    @After
    fun tearDown() {
        WorkManagerImpl.setDelegate(null)
        manager.closeDatabase()
    }

    private fun work(): WorkInfo? =
        WorkManager
            .getInstance(context)
            .getWorkInfosForUniqueWork(PERIODIC_CHECK_WORK_NAME)
            .get()
            .singleOrNull { !it.state.isFinished }

    /** In how many minutes the system may start the check, or null when it has no job for it. */
    private fun minutesToJob(): Long? =
        system.jobs[work()?.id.toString()]?.let { TimeUnit.MILLISECONDS.toMinutes(maxOf(it - now, 0)) }

    private fun pass(minutes: Long) {
        now += TimeUnit.MINUTES.toMillis(minutes)
    }

    /** The system starts the check, as its job does. */
    private fun startCheck() {
        val work = requireNotNull(work())
        manager.processor.startWork(StartStopToken(WorkGenerationalId(work.id.toString(), work.generation)))
    }

    private fun runMainUntil(isReached: () -> Boolean) {
        var steps = 0
        while (!isReached()) {
            check(steps++ < MOST_STEPS) { "not reached" }
            mainLooper.runOneTask()
        }
    }

    /** A check runs and queues chapters, whose work is enqueued just as the check ends: its next job is lost. */
    private fun loseTheJob() {
        startCheck()
        runMainUntil { work()?.state == WorkInfo.State.RUNNING }
        runMainUntil { work()?.state == WorkInfo.State.ENQUEUED }
        enqueueDownloads(context)
        assertNotNull(minutesToJob())
        mainLooper.idle()
        assertEquals(null, minutesToJob())
        assertEquals(WorkInfo.State.ENQUEUED, work()?.state)
    }

    @Test
    fun a_check_that_lost_its_job_has_one_again_for_the_same_time_once_the_app_is_opened() =
        runTest {
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            val scheduled = work()?.id
            loseTheJob()
            pass(minutes = 120)

            // What a start of the process does keeps the work, and leaves it without a job.
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            assertEquals(null, minutesToJob())
            renewPeriodicCheck(context)

            assertEquals(240L, minutesToJob())
            // The work of an install from before is the same one, so there are never two.
            assertEquals(scheduled, work()?.id)
        }

    @Test
    fun a_check_that_lost_its_job_days_ago_may_run_at_once() =
        runTest {
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            loseTheJob()
            pass(minutes = 3 * 24 * 60)

            renewPeriodicCheck(context)

            assertEquals(0L, minutesToJob())
        }

    @Test
    fun opening_the_app_often_neither_postpones_the_check_nor_adds_one() =
        runTest {
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            startCheck()
            mainLooper.idle()
            assertEquals(360L, minutesToJob())

            val opened =
                List(4) {
                    pass(minutes = 100)
                    repeat(2) { renewPeriodicCheck(context) }
                    minutesToJob()
                }

            assertEquals(listOf<Long?>(260L, 160L, 60L, 0L), opened)
            val work = requireNotNull(work())
            assertEquals(TimeUnit.HOURS.toMillis(6), work.periodicityInfo?.repeatIntervalMillis)
            assertEquals(NetworkType.CONNECTED, work.constraints.requiredNetworkType)
        }

    @Test
    fun a_failed_check_that_lost_its_job_keeps_its_backoff() =
        runTest {
            end = CompletableDeferred(ListenableWorker.Result.retry())
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            repeat(5) {
                startCheck()
                mainLooper.idle()
                pass(minutes = 60)
                renewPeriodicCheck(context)
            }
            loseTheJob()

            renewPeriodicCheck(context)

            // The sixth wait: 30 seconds and five times twice as long.
            assertEquals(16L, minutesToJob())
        }

    @Test
    fun a_check_that_runs_as_the_app_is_opened_goes_on_and_the_next_one_is_a_period_later() =
        runTest {
            end = CompletableDeferred()
            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            startCheck()
            mainLooper.idle()

            renewPeriodicCheck(context)
            assertEquals(WorkInfo.State.RUNNING, work()?.state)
            end.complete(ListenableWorker.Result.success())
            mainLooper.idle()

            assertEquals(360L, minutesToJob())
        }

    @Test
    fun opening_the_app_makes_no_check_where_none_is_wanted() =
        runTest {
            renewPeriodicCheck(context)
            assertEquals(null, work())

            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            applyPeriodicCheck(context, PeriodicCheck.NOT_NEEDED)
            renewPeriodicCheck(context)
            assertEquals(null, work())

            applyPeriodicCheck(context, PeriodicCheck.NEEDED)
            loseTheJob()
            cancelDownloads(context, FakeCore().also { it.downloads = ScriptedDownloads() })
            renewPeriodicCheck(context)
            assertEquals(null, work())
        }

    private companion object {
        const val MOST_STEPS = 100
    }
}
