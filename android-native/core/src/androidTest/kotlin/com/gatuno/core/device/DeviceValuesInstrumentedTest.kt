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
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.core.start.CoreInit
import com.gatuno.core.start.awaitCore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotSame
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
 * and only then is `Core` built. The values `Core` holds are the ones the shell supplies:
 *
 * - The lifecycle says "foreground", with the time the Activity started at. It does not change
 *   when the system recreates the Activity, and says "background" once the Activity stopped.
 * - The network is the kind of the device's default network, also in the values read before `Core`
 *   is built (#864).
 * - "Device can authenticate" is what the platform says on this device. The start value is
 *   read the same way, so this alone does not show that the shell supplies it again; the
 *   Robolectric test of `DeviceSupply` changes the answer between the two reads.
 *
 * This is the one test of the module that calls the accessor: it builds `Core` once per
 * process, and here it must be built after the Activity started. The other order, a Worker
 * first, is `HeadlessStartInstrumentedTest` of `:app`, which runs in a process of its own.
 *
 * The application of this test APK is not the app's, so the test registers [DeviceValues] as
 * the application class does, before the Activity starts. The values are read through probes
 * of the debug build. Every wait is bounded and says what it waited for.
 */
@RunWith(AndroidJUnit4::class)
class DeviceValuesInstrumentedTest {
    private val instrumentation = InstrumentationRegistry.getInstrumentation()
    private val context = instrumentation.targetContext

    /**
     * [block] on another thread, failing with [waitingFor] when it takes longer than the bound.
     * The thread is interrupted then, and a [block] that polls ends on it: see [until].
     */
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

    /**
     * Reads until [accepted] takes the value. `Thread.sleep` and not `SystemClock.sleep`: it
     * throws when the thread is interrupted, so the poll ends when [bounded] gives up.
     */
    private fun <T> until(
        read: () -> T,
        accepted: (T) -> Boolean,
    ): T {
        var value = read()
        while (!accepted(value)) {
            Thread.sleep(POLL_MS)
            value = read()
        }
        return value
    }

    private fun now(): ULong = SystemClock.elapsedRealtime().toULong()

    private fun builtCore(): Core {
        val answer = bounded("the accessor to build Core") { runBlocking { awaitCore(context) } }
        return (answer as CoreInit.Ready).core
    }

    private fun activityOf(scenario: ActivityScenario<StartedActivity>): Activity {
        var activity: Activity? = null
        scenario.onActivity { activity = it }
        return requireNotNull(activity) { "the scenario has no Activity" }
    }

    @Test
    fun anActivityStartedBeforeCoreIsBuiltIsForegroundAndItsStopIsBackground() {
        instrumentation.runOnMainSync { DeviceValues.register(context.applicationContext as Application) }

        assertNotEquals(NetworkKind.NONE, DeviceValues.startValues(context).network)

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
                theOtherValuesAreSupplied(device)
                aRecreationChangesNothing(scenario, device, lifecycle)
                device
            }

        val stopped = backgroundOnceEveryActivityStopped(device)
        assertTrue(
            "the background does not carry the time of the stop: ${stopped.elapsed} is before $afterStart",
            stopped.elapsed.value >= afterStart,
        )
    }

    private fun theOtherValuesAreSupplied(device: Device) {
        bounded("the network value to be the kind of the device's default network") {
            until(device::probeNetwork) { it != NetworkKind.NONE }
        }
        assertEquals(DeviceAuthentication.read(context), device.probeCanAuthenticate())
    }

    /**
     * The system recreates the Activity as it does for a rotation. The value carries the time
     * of its last change, so a "background" in between, however short, would leave a later
     * time behind: the value must be the very one read before.
     */
    private fun aRecreationChangesNothing(
        scenario: ActivityScenario<StartedActivity>,
        device: Device,
        before: Lifecycle,
    ) {
        val old = activityOf(scenario)
        bounded("the Activity to be recreated") { scenario.recreate() }
        assertNotSame("the Activity was not recreated", old, activityOf(scenario))
        // The check for a recreation that never came back is posted to the main thread.
        instrumentation.waitForIdleSync()
        assertEquals(before, device.probeLifecycle())
    }

    /**
     * The lifecycle once it is "background", polled up to the bound. The scenario is closed, so
     * the Activity of the test has stopped. The value can still say "foreground" for a moment:
     * to close, the scenario starts an empty Activity of its own in this process, which counts
     * as any started Activity does, and finishes it without waiting.
     */
    private fun backgroundOnceEveryActivityStopped(device: Device): Lifecycle =
        bounded("the lifecycle value to be background after the Activity stopped") {
            until(device::probeLifecycle) { it.state == AppState.BACKGROUND }
        }

    private companion object {
        /** The bound of every wait of this test. */
        const val WAIT_SECONDS = 120L
        const val POLL_MS = 100L
    }
}
