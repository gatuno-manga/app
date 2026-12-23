package com.gatuno.app.background

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.work.ListenableWorker
import androidx.work.ListenableWorker.Result
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.TestListenableWorkerBuilder
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A Worker of the shell over a fake accessor, built by WorkManager's test builder with no Activity. */
@RunWith(RobolectricTestRunner::class)
class CoreWorkerTest {
    private val start = FakeCoreStart()
    private val worked = mutableListOf<Core>()

    private inner class RecordingWorker(
        context: Context,
        parameters: WorkerParameters,
        start: CoreStart,
    ) : CoreWorker(context, parameters, start) {
        override suspend fun doWork(core: Core): Result {
            worked += core
            return Result.success()
        }
    }

    private fun worker(): CoreWorker {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker = RecordingWorker(appContext, workerParameters, start)
            }
        val context = ApplicationProvider.getApplicationContext<Context>()
        return TestListenableWorkerBuilder<RecordingWorker>(context).setWorkerFactory(factory).build()
    }

    @Test
    fun a_failed_init_is_retry_with_backoff_and_the_work_does_not_run() =
        runTest {
            start.answer(CoreInit.Failed(InitException.StorageUnavailable()))

            val result = worker().doWork()

            assertEquals(Result.retry(), result)
            assertEquals(emptyList<Core>(), worked)
            // The Worker waits for a new process: it never asks for the explicit Retry.
            assertEquals(0, start.retries)
        }

    @Test
    fun the_work_runs_over_the_core_of_the_accessor_and_its_result_is_the_workers() =
        runTest {
            val core = FakeCore()
            start.answer(CoreInit.Ready(core))

            val result = worker().doWork()

            assertEquals(Result.success(), result)
            assertEquals(listOf<Core>(core), worked)
        }
}
