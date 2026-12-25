package com.gatuno.app.background

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.work.ListenableWorker
import androidx.work.ListenableWorker.Result
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.TestListenableWorkerBuilder
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.CheckEnd
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The periodic Worker over a fake accessor and a scripted `Downloads`: it holds no logic. */
@RunWith(RobolectricTestRunner::class)
class PeriodicCheckWorkerTest {
    private val start = FakeCoreStart()
    private val downloads = ScriptedDownloads()
    private val core = FakeCore().also { it.downloads = downloads }

    private fun worker(): PeriodicCheckWorker {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker = PeriodicCheckWorker(appContext, workerParameters, start)
            }
        val context = ApplicationProvider.getApplicationContext<Context>()
        return TestListenableWorkerBuilder<PeriodicCheckWorker>(context).setWorkerFactory(factory).build()
    }

    @Test
    fun a_failed_init_is_retry_with_backoff_and_nothing_is_asked() =
        runTest {
            start.answer(CoreInit.Failed(InitException.StorageUnavailable()))

            assertEquals(Result.retry(), worker().doWork())
            assertEquals(emptyList<String>(), downloads.calls)
        }

    @Test
    fun every_end_but_a_failed_check_is_a_success_and_the_worker_asks_rust_once() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val ends = CheckEnd.entries.filter { it != CheckEnd.FAILED }
            for (end in ends) {
                val scripted = ScriptedDownloads()
                core.downloads = scripted
                scripted.finishCheck(end)

                assertEquals("for $end", Result.success(), worker().doWork())
                assertEquals("for $end", listOf("checkNewChapters"), scripted.calls)
            }
        }

    @Test
    fun a_failed_check_is_tried_again_with_backoff() =
        runTest {
            start.answer(CoreInit.Ready(core))
            downloads.finishCheck(CheckEnd.FAILED)

            assertEquals(Result.retry(), worker().doWork())
        }

    @Test
    fun a_cancelled_work_asks_rust_to_stop_the_check_and_leaves_the_downloads_alone() =
        runTest {
            start.answer(CoreInit.Ready(core))
            val work = async(start = CoroutineStart.UNDISPATCHED) { worker().doWork() }
            advanceUntilIdle()

            work.cancelAndJoin()

            assertEquals(listOf("checkNewChapters", "stopCheck"), downloads.calls)
        }
}
