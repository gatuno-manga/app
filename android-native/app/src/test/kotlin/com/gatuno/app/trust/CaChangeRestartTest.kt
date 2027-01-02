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

/** The empty window of a restart in front. */
internal class Cover :
    Activity(),
    ShowsNothing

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
    private val scope: TestScope,
    io: CoroutineDispatcher = StandardTestDispatcher(scope.testScheduler),
) : TrustingProcess {
    var store = setOf(SYSTEM)
    var reads = 0
    val done = mutableListOf<String>()

    /** Not complete while work runs that is not to be cut off. */
    var work = CompletableDeferred(Unit)
    var allowed = true
    var leftForNext = CompletableDeferred(Unit)
    private val restart = CaChangeRestart(scope, io, this).apply { remember() }

    override fun cas(): Set<String> {
        reads++
        return store
    }

    override fun now() = scope.testScheduler.currentTime

    override val idle get() = work.isCompleted

    override suspend fun settle() = work.await()

    override suspend fun mayEnd() = allowed

    override fun cover(front: Activity) {
        done += "covered"
    }

    override suspend fun beforeEnd() {
        done += "left"
        leftForNext.await()
    }

    override fun end() {
        done += "ended"
    }

    private val activity: Activity = Robolectric.buildActivity(Activity::class.java).get()
    private val replaced = Robolectric.buildActivity(Replaced::class.java).get()
    private val cover = Robolectric.buildActivity(Cover::class.java).get()

    fun show() = restart.onActivityStarted(activity)

    fun leave() = restart.onActivityStopped(activity)

    /** The system starts the cover and then stops the Activity below it. */
    fun underCover() {
        restart.onActivityStarted(cover)
        leave()
    }

    /** The Activity stops for a new configuration and its successor starts at once. */
    fun rotate() {
        restart.onActivityStopped(replaced)
        restart.onActivityStarted(activity)
    }

    fun broadcast() = restart.storeChanged { done += "answered" }

    /** The app is on screen for a while, then the user leaves it. */
    fun use() {
        show()
        scope.testScheduler.advanceTimeBy(APPEAR_MILLIS + 1)
        leave()
        scope.testScheduler.runCurrent()
    }

    /** The app appears and the broadcast the system held back arrives. */
    fun returnWithTheBroadcast() {
        show()
        broadcast()
    }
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
            process.use()
            process.store += USER

            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    @Test
    fun `a removed CA ends the process`() =
        process { process ->
            process.store = emptySet()

            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    @Test
    fun `a process started after the change stays`() =
        process { process ->
            process.broadcast()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    /** Nothing is read when the app is merely used: the broadcast says when to look. */
    @Test
    fun `leaving and returning reads no CA`() =
        process { process ->
            process.store += USER
            repeat(5) { process.use() }
            advanceUntilIdle()

            assertEquals(1, process.reads)
            assertEquals(emptyList<String>(), process.done)
        }

    @Test
    fun `a broadcast that arrives as the app appears covers it, and ends it once it is under the cover`() =
        process { process ->
            process.use()
            process.store += USER

            process.returnWithTheBroadcast()
            advanceUntilIdle()
            assertEquals(listOf("answered", "covered"), process.done)

            process.underCover()
            advanceUntilIdle()
            assertEquals(listOf("answered", "covered", "left", "ended"), process.done)
        }

    @Test
    fun `an app that was on screen when the CAs changed is left alone until it is left`() =
        process { process ->
            process.show()
            advanceTimeBy(APPEAR_MILLIS + 1)
            process.store = emptySet()

            process.broadcast()
            advanceUntilIdle()
            assertEquals(listOf("answered"), process.done)

            process.leave()
            advanceUntilIdle()
            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    @Test
    fun `a new configuration is neither leaving nor appearing`() =
        process { process ->
            process.show()
            advanceTimeBy(APPEAR_MILLIS + 1)
            process.rotate()
            process.store += USER
            process.broadcast()
            advanceUntilIdle()

            process.rotate()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    /** A form that is being sent, a first set-up: both run under the hold. */
    @Test
    fun `running work is waited for before a process with nothing seen ends`() =
        process { process ->
            process.work = CompletableDeferred()
            process.store += USER
            process.broadcast()
            advanceUntilIdle()
            assertEquals(listOf("answered"), process.done)

            process.work.complete(Unit)
            advanceUntilIdle()

            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    @Test
    fun `work that begins while the next process is prepared is waited for too`() =
        process { process ->
            process.leftForNext = CompletableDeferred()
            process.store += USER
            process.broadcast()
            advanceUntilIdle()

            process.work = CompletableDeferred()
            process.leftForNext.complete(Unit)
            advanceUntilIdle()
            assertEquals(listOf("answered", "left"), process.done)

            process.work.complete(Unit)
            advanceUntilIdle()
            assertEquals(listOf("answered", "left", "left", "ended"), process.done)
        }

    @Test
    fun `work that ends soon delays the cover`() =
        process { process ->
            process.work = CompletableDeferred()
            process.store += USER
            process.returnWithTheBroadcast()
            advanceTimeBy(FRONT_WAIT_MILLIS - 1)
            assertEquals(listOf("answered"), process.done)

            process.work.complete(Unit)
            runCurrent()

            assertEquals(listOf("answered", "covered"), process.done)
        }

    @Test
    fun `work that goes on in front is not cut off by a cover, and the process ends once the app is left`() =
        process { process ->
            process.work = CompletableDeferred()
            process.store += USER
            process.returnWithTheBroadcast()
            advanceTimeBy(FRONT_WAIT_MILLIS + 1)

            process.work.complete(Unit)
            advanceUntilIdle()
            assertEquals(listOf("answered"), process.done)

            process.leave()
            advanceUntilIdle()
            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    /** A server change, or too many restarts: see [ThisProcessTest]. */
    @Test
    fun `a process that may not end is neither covered nor ended`() =
        process { process ->
            process.allowed = false
            process.store += USER
            process.returnWithTheBroadcast()
            advanceUntilIdle()
            process.leave()
            advanceUntilIdle()

            assertEquals(listOf("answered"), process.done)
        }

    @Test
    fun `the app is covered once, so a cover that gave up is not followed by another`() =
        process { process ->
            process.store += USER
            process.returnWithTheBroadcast()
            advanceUntilIdle()
            process.underCover()
            // The process did not end in the time the cover waits: the app appears again.
            runCurrent()
            process.show()
            advanceUntilIdle()

            assertEquals(1, process.done.count { it == "covered" })
        }

    @Test
    fun `broadcast after broadcast ends the process once`() =
        process { process ->
            repeat(3) { times ->
                process.store = setOf("user:$times")
                process.broadcast()
                runCurrent()
            }
            advanceUntilIdle()

            assertEquals(1, process.done.count { it == "ended" })
        }

    @Test
    fun `the process stays for the time the system takes the saved state in`() =
        process { process ->
            process.store += USER
            process.broadcast()

            advanceTimeBy(UNSEEN_MILLIS)
            assertEquals(listOf("answered"), process.done)
            runCurrent()
            assertEquals(listOf("answered", "left", "ended"), process.done)
        }

    @Test
    fun `an app that appears again in that time is not ended by the timer`() =
        process { process ->
            process.store += USER
            process.broadcast()
            advanceTimeBy(UNSEEN_MILLIS / 2)

            process.show()
            advanceUntilIdle()

            assertEquals(listOf("answered", "covered"), process.done)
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
}
