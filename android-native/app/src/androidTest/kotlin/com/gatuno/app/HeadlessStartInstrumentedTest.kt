package com.gatuno.app

import android.app.Activity
import android.content.Context
import androidx.compose.ui.test.junit4.v2.createEmptyComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import androidx.work.ListenableWorker
import androidx.work.ListenableWorker.Result
import androidx.work.WorkerFactory
import androidx.work.WorkerParameters
import androidx.work.testing.TestListenableWorkerBuilder
import com.gatuno.app.background.CoreWorker
import com.gatuno.core.BuildConfig
import com.gatuno.core.device.ResumedActivityHolder
import com.gatuno.core.ffi.Core
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** A Worker of the shell that keeps the `Core` it was given. */
internal class AskingWorker(
    context: Context,
    parameters: WorkerParameters,
) : CoreWorker(context, parameters) {
    override suspend fun doWork(core: Core): Result {
        given = core
        return Result.success()
    }

    companion object {
        @Volatile
        var given: Core? = null
    }
}

/**
 * The real library through the real accessor (#564): a Worker builds `Core` in a process with
 * no Activity, and the Activity that starts later gets that same `Core`.
 *
 * This is the one test of the module that starts the Activity or calls the accessor. Every
 * instrumented test of a module runs in one process and the accessor builds `Core` once per
 * process, so a second test that did either could run first and build `Core` from an Activity.
 */
@RunWith(AndroidJUnit4::class)
class HeadlessStartInstrumentedTest {
    @get:Rule
    val compose = createEmptyComposeRule()

    private val context: Context = InstrumentationRegistry.getInstrumentation().targetContext

    /** Built as WorkManager builds it, from a context and parameters, with no Activity. */
    private fun worker(): AskingWorker {
        val factory =
            object : WorkerFactory() {
                override fun createWorker(
                    appContext: Context,
                    workerClassName: String,
                    workerParameters: WorkerParameters,
                ): ListenableWorker = AskingWorker(appContext, workerParameters)
            }
        return TestListenableWorkerBuilder<AskingWorker>(context).setWorkerFactory(factory).build()
    }

    @Test
    fun aWorkerBuildsCoreWithNoActivityAndTheActivityThatStartsLaterGetsTheSameCore() {
        assertNull("an Activity is resumed before the Worker ran", ResumedActivityHolder.current())

        val result = runBlocking { withTimeout(START_TIMEOUT_MS) { worker().doWork() } }

        assertEquals(Result.success(), result)
        val fromWorker = requireNotNull(AskingWorker.given) { "the Worker was given no Core" }
        assertEquals(BuildConfig.RUST_CORE_VERSION, fromWorker.version())

        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            var activity: Activity? = null
            var held: Activity? = null
            scenario.onActivity {
                activity = it
                held = ResumedActivityHolder.current()
            }
            assertSame(activity, held)

            val fromActivity = runBlocking { withTimeout(START_TIMEOUT_MS) { awaitCore(requireNotNull(activity)) } }
            assertSame(fromWorker, (fromActivity as CoreInit.Ready).core)
            // The Activity went on to the app: it is not on the init-error screen.
            compose.waitForIdle()
            compose.onNodeWithText(context.getString(R.string.app_init_error_title)).assertDoesNotExist()
        }
        assertNull(ResumedActivityHolder.current())
    }

    private companion object {
        /** A bound on the wait for the real start, so a start that hangs fails the test. */
        const val START_TIMEOUT_MS = 120_000L
    }
}
