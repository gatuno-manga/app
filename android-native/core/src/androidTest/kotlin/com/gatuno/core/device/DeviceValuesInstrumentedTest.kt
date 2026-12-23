package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.os.SystemClock
import androidx.test.core.app.ActivityScenario
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Device
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

/** An Activity with nothing in it: the test needs one that is started, not what it shows. */
class StartedActivity : Activity()

/**
 * The order of a launch from the launcher, with the real library (#652): the Activity starts,
 * and only then is `Core` built. The lifecycle value `Core` holds says "foreground", with the
 * time the Activity started at, and "background" once that Activity stopped.
 *
 * This is the one test of the module that calls the accessor: it builds `Core` once per
 * process, and here it must be built after the Activity started. The other order, a Worker
 * first, is `HeadlessStartInstrumentedTest` of `:app`, which runs in a process of its own.
 *
 * The application of this test APK is not the app's, so the test registers [DeviceValues] as
 * the application class does, before the Activity starts. The value is read through a probe of
 * the debug build. Every wait is bounded and says what it waited for.
 */
@RunWith(AndroidJUnit4::class)
class DeviceValuesInstrumentedTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext

    /** [block] on another thread, failing with [waitingFor] when it takes longer than the bound. */
    private fun <T> bounded(
        waitingFor: String,
        block: () -> T,
    ): T {
        val executor = Executors.newSingleThreadExecutor()
        try {
            return executor.submit(block).get(WAIT_SECONDS, TimeUnit.SECONDS)
        } catch (_: TimeoutException) {
            throw AssertionError("Gave up after $WAIT_SECONDS s waiting for $waitingFor")
        } finally {
            executor.shutdownNow()
        }
    }

    private fun now(): ULong = SystemClock.elapsedRealtime().toULong()

    private fun builtCore(): Core {
        val answer = bounded("the accessor to build Core") { runBlocking { awaitCore(context) } }
        return (answer as CoreInit.Ready).core
    }

    @Test
    fun anActivityStartedBeforeCoreIsBuiltIsForegroundAndItsStopIsBackground() {
        instrumentation.runOnMainSync { DeviceValues.register(context.applicationContext as Application) }

        val beforeStart = now()
        val scenario = bounded("the Activity to resume") { ActivityScenario.launch(StartedActivity::class.java) }
        val afterStart = now()
        val device =
            scenario.use {
                // Core is built only now, with the Activity already started and resumed.
                val device = builtCore().device()

                val lifecycle = device.probeLifecycle()
                assertEquals(AppState.FOREGROUND, lifecycle.state)
                assertTrue(
                    "the time is not the one the Activity started at: $beforeStart <= ${lifecycle.elapsed} <= $afterStart",
                    lifecycle.elapsed.value in beforeStart..afterStart,
                )
                device
            }

        val stopped = backgroundOnceEveryActivityStopped(device)
        assertTrue("the stop has the time of the start", stopped.elapsed.value >= afterStart)
    }

    /**
     * The lifecycle once it is "background", polled up to the bound. The scenario is closed, so
     * the Activity of the test has stopped. The value can still say "foreground" for a moment:
     * to close, the scenario starts an empty Activity of its own in this process, which counts
     * as any started Activity does, and finishes it without waiting.
     */
    private fun backgroundOnceEveryActivityStopped(device: Device): Lifecycle =
        bounded("the lifecycle value to be background after the Activity stopped") {
            var lifecycle = device.probeLifecycle()
            while (lifecycle.state != AppState.BACKGROUND) {
                SystemClock.sleep(POLL_MS)
                lifecycle = device.probeLifecycle()
            }
            lifecycle
        }

    private companion object {
        /** The bound of every wait of this test. */
        const val WAIT_SECONDS = 120L
        const val POLL_MS = 100L
    }
}
