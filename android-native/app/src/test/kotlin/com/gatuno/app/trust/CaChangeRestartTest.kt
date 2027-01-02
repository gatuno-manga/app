package com.gatuno.app.trust

import android.app.Activity
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import kotlin.coroutines.CoroutineContext

private const val SYSTEM = "system:0a.0"
private const val USER = "user:1b.0 ab"

/** An Activity that is being replaced for a new configuration. */
internal class Replaced : Activity() {
    override fun isChangingConfigurations() = true
}

/** Keeps the first task it is given, the read of the start, until [release]. */
private class HeldFirst(
    private val then: CoroutineDispatcher,
) : CoroutineDispatcher() {
    private var held: Pair<CoroutineContext, Runnable>? = null
    private var first = true

    override fun dispatch(
        context: CoroutineContext,
        block: Runnable,
    ) {
        if (first) {
            first = false
            held = context to block
        } else {
            then.dispatch(context, block)
        }
    }

    fun release() = held?.let { (context, block) -> then.dispatch(context, block) }
}

/** A process over a CA store the test changes, which records what was done in it. */
private class Process(
    scope: TestScope,
    io: CoroutineDispatcher = StandardTestDispatcher(scope.testScheduler),
) : TrustingProcess {
    var store = setOf(SYSTEM)
    val done = mutableListOf<String>()
    var leftForNext = CompletableDeferred(Unit)
    val restart =
        CaChangeRestart(
            scope = scope,
            io = io,
            process = this,
        ).apply { remember() }

    override fun cas() = store

    override suspend fun beforeEnd() {
        done += "left"
        leftForNext.await()
    }

    override fun end() {
        done += "ended"
    }

    private val activity: Activity = Robolectric.buildActivity(Activity::class.java).get()
    private val replaced = Robolectric.buildActivity(Replaced::class.java).get()

    fun show() = restart.onActivityStarted(activity)

    fun leave() = restart.onActivityStopped(activity)

    /** The Activity stops for a new configuration and its successor starts at once. */
    fun rotate() {
        restart.onActivityStopped(replaced)
        restart.onActivityStarted(activity)
    }

    fun broadcast() = restart.storeChanged { done += "answered" }
}

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
class CaChangeRestartTest {
    private fun process(block: suspend TestScope.(Process) -> Unit) =
        runTest {
            val process = Process(this)
            runCurrent()
            block(process)
        }

    @Test
    fun `an installed CA ends a process with nothing seen, after what is to go on is left`() =
        process { process ->
            process.store += USER

            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("left", "ended", "answered"), process.done)
        }

    @Test
    fun `a removed CA ends the process`() =
        process { process ->
            process.store = emptySet()

            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("left", "ended", "answered"), process.done)
        }

    @Test
    fun `a process started after the change stays`() =
        process { process ->
            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    @Test
    fun `the app is not closed while it is seen, and ends when it is left`() =
        process { process ->
            process.show()
            process.store += USER

            process.broadcast()
            advanceUntilIdle()
            assertEquals(listOf("answered"), process.done)

            process.leave()
            advanceUntilIdle()
            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    /** No broadcast: Android 14 keeps it from a cached process until the app is used again. */
    @Test
    fun `a return to the app after a change ends the process inside onStart`() =
        process { process ->
            process.show()
            process.leave()
            advanceUntilIdle()
            process.store += USER

            process.show()

            // Nothing was advanced: the end did not wait for a coroutine.
            assertEquals(listOf("ended"), process.done)
        }

    @Test
    fun `leaving and returning without a change does nothing`() =
        process { process ->
            process.show()
            process.leave()
            advanceUntilIdle()
            process.show()

            assertEquals(emptyList<String>(), process.done)
        }

    @Test
    fun `the first start of a process that has just started reads nothing`() =
        process { process ->
            process.store += USER

            process.show()
            advanceUntilIdle()

            assertEquals(emptyList<String>(), process.done)
        }

    /** A work or a broadcast started it long ago, and the change came since. */
    @Test
    fun `the first start of a process that ran unseen ends it after a change`() =
        process { process ->
            advanceTimeBy(HEADLESS_MILLIS + 1)
            process.store += USER

            process.show()

            assertEquals(listOf("ended"), process.done)
        }

    /** The broadcast is answered only once there is something to compare with. */
    @Test
    fun `a broadcast that comes before the CAs of the start are read waits for them`() =
        runTest {
            val io = HeldFirst(StandardTestDispatcher(testScheduler))
            val process = Process(this, io)
            process.broadcast()
            runCurrent()
            val beforeTheRead = process.done.toList()

            // Released before the assertions: a held task would keep a failed test from ending.
            io.release()
            advanceUntilIdle()

            assertEquals(emptyList<String>(), beforeTheRead)
            assertEquals(listOf("answered"), process.done)
        }

    @Test
    fun `a new configuration is neither leaving nor returning`() =
        process { process ->
            process.show()
            process.store += USER
            process.broadcast()
            advanceUntilIdle()

            process.rotate()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    @Test
    fun `the process stays for the time the system takes the saved state in`() =
        process { process ->
            process.store += USER
            process.broadcast()

            advanceTimeBy(UNSEEN_MILLIS)
            assertEquals(emptyList<String>(), process.done)
            runCurrent()
            assertEquals(listOf("left", "ended", "answered"), process.done)
        }

    @Test
    fun `an app that is seen again in that time does not end by the timer`() =
        process { process ->
            process.store += USER
            process.broadcast()

            advanceTimeBy(UNSEEN_MILLIS / 2)
            process.show()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    @Test
    fun `leaving again starts the time anew`() =
        process { process ->
            process.store += USER
            process.broadcast()

            advanceTimeBy(UNSEEN_MILLIS / 2)
            process.show()
            process.leave()
            advanceTimeBy(UNSEEN_MILLIS - 1)

            assertEquals(false, "ended" in process.done)
            advanceUntilIdle()
            assertEquals(true, "ended" in process.done)
        }

    /** A process young enough that its first start is no return: only the timer could end it. */
    @Test
    fun `an app opened while the work is saved stays, and ends when it is left`() =
        process { process ->
            process.leftForNext = CompletableDeferred()
            process.store += USER
            process.broadcast()
            advanceTimeBy(UNSEEN_MILLIS + 1)

            process.show()
            process.leftForNext.complete(Unit)
            advanceUntilIdle()
            assertEquals(listOf("left", "answered"), process.done)

            process.leave()
            advanceUntilIdle()
            assertEquals(listOf("left", "answered", "left", "ended"), process.done)
        }

    @Test
    fun `a change stays one after the store is as it was`() =
        process { process ->
            process.show()
            process.store += USER
            process.broadcast()
            advanceUntilIdle()
            process.store -= USER
            process.broadcast()
            advanceUntilIdle()

            process.leave()
            advanceUntilIdle()

            assertEquals(listOf("answered", "answered", "left", "ended"), process.done)
        }
}
