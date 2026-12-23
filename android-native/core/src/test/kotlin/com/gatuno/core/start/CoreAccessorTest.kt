package com.gatuno.core.start

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import com.gatuno.core.ffi.RecoveryError
import com.gatuno.testing.FakeCore
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.async
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * The accessor over a fake factory: the JVM cannot load the Rust library, so the factory hands
 * out a `FakeCore` in place of `Core::new()`. The real library is in the instrumented tests.
 */
@OptIn(ExperimentalCoroutinesApi::class)
class CoreAccessorTest {
    /** A factory that counts its calls and answers what [answers] holds for each, in order. */
    private class ScriptedFactory(
        private vararg val answers: () -> Core,
    ) : CoreFactory {
        val calls = AtomicInteger()

        override fun build(): Core = answers[calls.getAndIncrement()]()
    }

    private fun TestScope.accessor(factory: CoreFactory) = CoreAccessor(factory, StandardTestDispatcher(testScheduler))

    private fun core(answer: CoreInit): Core = (answer as CoreInit.Ready).core

    @Test
    fun theFirstCallBuildsCoreAndALaterCallGetsTheSameOne() =
        runTest {
            val factory = ScriptedFactory({ FakeCore() })
            val accessor = accessor(factory)

            val first = accessor.await()
            val second = accessor.await()

            assertSame(core(first), core(second))
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun anActivityAndAWorkerThatCallAtTheSameTimeGetTheSameCoreBuiltOnce() =
        runTest {
            val factory = ScriptedFactory({ FakeCore() })
            val accessor = accessor(factory)

            // Both wait before the factory has run: the test dispatcher runs nothing until asked.
            val activity = async(start = CoroutineStart.UNDISPATCHED) { accessor.await() }
            val worker = async(start = CoroutineStart.UNDISPATCHED) { accessor.await() }
            assertFalse(activity.isCompleted || worker.isCompleted)
            assertEquals(0, factory.calls.get())
            advanceUntilIdle()

            assertSame(core(activity.await()), core(worker.await()))
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun callersOnManyThreadsGetTheSameCoreBuiltOnce() {
        val entered = CountDownLatch(1)
        val release = CountDownLatch(1)
        val calls = AtomicInteger()
        val accessor =
            CoreAccessor({
                calls.incrementAndGet()
                entered.countDown()
                release.await()
                FakeCore()
            })
        val pool = Executors.newFixedThreadPool(CALLERS)
        try {
            val first = pool.submit<CoreInit> { runBlocking { accessor.await() } }
            // The build is running, so every caller from here on finds it started.
            assertTrue(entered.await(WAIT_SECONDS, TimeUnit.SECONDS))
            val others = List(CALLERS - 1) { pool.submit<CoreInit> { runBlocking { accessor.await() } } }
            release.countDown()

            val cores = (others + first).map { core(it.get(WAIT_SECONDS, TimeUnit.SECONDS)) }
            assertEquals(1, cores.distinct().size)
            assertEquals(1, calls.get())
        } finally {
            release.countDown()
            pool.shutdownNow()
        }
    }

    /**
     * Releases [CALLERS] threads from a barrier into [call] at the same moment and returns
     * what each got. [called] is counted down by each thread just before it calls.
     */
    private fun race(
        called: CountDownLatch,
        call: suspend () -> CoreInit,
    ): List<CoreInit> {
        val barrier = CyclicBarrier(CALLERS)
        val pool = Executors.newFixedThreadPool(CALLERS)
        try {
            val answers =
                List(CALLERS) {
                    pool.submit<CoreInit> {
                        barrier.await(WAIT_SECONDS, TimeUnit.SECONDS)
                        called.countDown()
                        runBlocking { call() }
                    }
                }
            return answers.map { it.get(WAIT_SECONDS, TimeUnit.SECONDS) }
        } finally {
            pool.shutdownNow()
        }
    }

    @Test
    fun threadsReleasedTogetherWhileNoAttemptExistsBuildOneCore() {
        // The window between "no attempt" and "attempt stored" is a few instructions wide, so
        // the race is run many times: without the lock some round builds twice.
        repeat(ROUNDS) { round ->
            val called = CountDownLatch(CALLERS)
            val calls = AtomicInteger()
            val accessor =
                CoreAccessor({
                    calls.incrementAndGet()
                    // Holds the build until every thread has gone into the accessor.
                    called.await(WAIT_SECONDS, TimeUnit.SECONDS)
                    FakeCore()
                })

            val cores = race(called) { accessor.await() }.map { core(it) }

            assertEquals("round $round", 1, calls.get())
            assertEquals("round $round", 1, cores.distinct().size)
        }
    }

    @Test
    fun aRetryRacedByManyThreadsBuildsOneMoreCore() {
        repeat(ROUNDS) { round ->
            val called = CountDownLatch(CALLERS)
            val calls = AtomicInteger()
            val accessor =
                CoreAccessor({
                    if (calls.incrementAndGet() == 1) throw InitException.StorageUnavailable()
                    called.await(WAIT_SECONDS, TimeUnit.SECONDS)
                    FakeCore()
                })
            assertTrue(runBlocking { accessor.await() } is CoreInit.Failed)

            val cores =
                race(called) {
                    accessor.retry()
                    accessor.await()
                }.map { core(it) }

            assertEquals("round $round", 2, calls.get())
            assertEquals("round $round", 1, cores.distinct().size)
        }
    }

    @Test
    fun coreIsBuiltOffTheThreadThatCalls() {
        var built: Thread? = null
        val accessor =
            CoreAccessor({
                built = Thread.currentThread()
                FakeCore()
            })

        runBlocking { accessor.await() }

        assertNotSame(Thread.currentThread(), built)
    }

    @Test
    fun aFailedInitIsATypedErrorWithItsCause() =
        runTest {
            val cause = InitException.RecoveryFailed(RecoveryError.STORAGE_FULL)
            val accessor = accessor(ScriptedFactory({ throw cause }))

            val answer = accessor.await()

            assertSame(cause, (answer as CoreInit.Failed).error)
        }

    @Test
    fun aFailedInitIsNotRetriedOnTheNextCall() =
        runTest {
            val cause = InitException.StorageUnavailable()
            val factory = ScriptedFactory({ throw cause }, { FakeCore() })
            val accessor = accessor(factory)

            accessor.await()
            val again = accessor.await()

            assertSame(cause, (again as CoreInit.Failed).error)
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun anExplicitRetryBuildsAgainAndTheNewAnswerStays() =
        runTest {
            val factory = ScriptedFactory({ throw InitException.MigrationFailed() }, { FakeCore() })
            val accessor = accessor(factory)
            accessor.await()

            accessor.retry()
            val retried = accessor.await()

            assertSame(core(retried), core(accessor.await()))
            assertEquals(2, factory.calls.get())
        }

    @Test
    fun aRetryAfterASecondFailureAnswersTheSecondCause() =
        runTest {
            val second = InitException.NetworkUnavailable()
            val accessor = accessor(ScriptedFactory({ throw InitException.BootstrapUnreadable() }, { throw second }))
            accessor.await()

            accessor.retry()

            assertSame(second, (accessor.await() as CoreInit.Failed).error)
        }

    @Test
    fun aRetryChangesNothingOnceCoreIsBuilt() =
        runTest {
            val factory = ScriptedFactory({ FakeCore() }, { FakeCore() })
            val accessor = accessor(factory)
            val built = core(accessor.await())

            accessor.retry()

            assertSame(built, core(accessor.await()))
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun aRetryChangesNothingWhileCoreIsBeingBuilt() =
        runTest {
            val factory = ScriptedFactory({ FakeCore() }, { FakeCore() })
            val accessor = accessor(factory)
            val waiting = async(start = CoroutineStart.UNDISPATCHED) { accessor.await() }

            accessor.retry()
            advanceUntilIdle()

            assertSame(core(waiting.await()), core(accessor.await()))
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun aCallerThatIsCancelledDoesNotStopTheBuildForTheOthers() =
        runTest {
            val factory = ScriptedFactory({ FakeCore() })
            val accessor = accessor(factory)
            val gone = launch(start = CoroutineStart.UNDISPATCHED) { accessor.await() }
            val stays = async(start = CoroutineStart.UNDISPATCHED) { accessor.await() }

            gone.cancelAndJoin()
            runCurrent()

            assertTrue(stays.await() is CoreInit.Ready)
            assertEquals(1, factory.calls.get())
        }

    @Test
    fun aFailureThatIsNoInitErrorIsThrownToEveryCallAndNeverRetried() {
        val factory = ScriptedFactory({ throw UnsatisfiedLinkError("no library") }, { FakeCore() })
        val accessor = CoreAccessor(factory)

        assertThrows(UnsatisfiedLinkError::class.java) { runBlocking { accessor.await() } }
        accessor.retry()
        assertThrows(UnsatisfiedLinkError::class.java) { runBlocking { accessor.await() } }
        assertEquals(1, factory.calls.get())
    }

    @Test
    fun theShellSuppliesItsValuesOnceToTheCoreEveryCallerGets() {
        val called = CountDownLatch(CALLERS)
        val suppliedTo = CopyOnWriteArrayList<Core>()
        val factory =
            supplied(
                read = {},
                build = {
                    // Holds the build until every thread has gone into the accessor.
                    called.await(WAIT_SECONDS, TimeUnit.SECONDS)
                    FakeCore()
                },
                supply = { core, _ -> suppliedTo += core },
            )
        val accessor = CoreAccessor(factory)

        val cores = race(called) { accessor.await() }.map { core(it) }

        assertEquals(1, suppliedTo.size)
        assertSame(suppliedTo.single(), cores.distinct().single())
    }

    @Test
    fun theValuesAreSuppliedBeforeACallerGetsCore() =
        runTest {
            var suppliedTo: Core? = null
            val factory = supplied(read = {}, build = { FakeCore() }, supply = { core, _ -> suppliedTo = core })
            val accessor = accessor(factory)
            val waiting = async(start = CoroutineStart.UNDISPATCHED) { accessor.await() }
            assertEquals(null, suppliedTo)

            val got = core(waiting.await())

            assertSame(got, suppliedTo)
        }

    @Test
    fun theValuesCoreWasBuiltFromAreTheOnesHandedOverWithIt() =
        runTest {
            val reads = AtomicInteger()
            val builtFrom = mutableListOf<Int>()
            val handedOver = mutableListOf<Int>()
            val factory =
                supplied(
                    read = { reads.incrementAndGet() },
                    build = { values ->
                        builtFrom += values
                        FakeCore()
                    },
                    supply = { _, values -> handedOver += values },
                )

            accessor(factory).await()

            assertEquals(listOf(1), builtFrom)
            assertEquals(listOf(1), handedOver)
        }

    @Test
    fun aFailedInitSuppliesNothingAndTheRetrySuppliesTheCoreItBuiltWithValuesReadAgain() =
        runTest {
            val reads = AtomicInteger()
            val builds = ScriptedFactory({ throw InitException.StorageUnavailable() }, { FakeCore() })
            val supplies = mutableListOf<Pair<Core, Int>>()
            val factory =
                supplied(
                    read = { reads.incrementAndGet() },
                    build = { builds.build() },
                    supply = { core, values -> supplies += core to values },
                )
            val accessor = accessor(factory)

            assertTrue(accessor.await() is CoreInit.Failed)
            assertEquals(emptyList<Pair<Core, Int>>(), supplies)
            accessor.retry()
            val retried = core(accessor.await())
            accessor.await()

            assertEquals(listOf(retried to 2), supplies)
        }

    private companion object {
        const val CALLERS = 8
        const val ROUNDS = 300
        const val WAIT_SECONDS = 30L
    }
}
