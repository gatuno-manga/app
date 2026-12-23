package com.gatuno.core.stream

import com.gatuno.core.ffi.ErrorCode
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.concurrent.thread
import kotlin.time.Duration.Companion.seconds

/**
 * The Rust side of a watchable value, as the bridge behaves: a subscriber is told the current
 * value when it subscribes, then each change, and `closed` when the value is dropped.
 */
private class FakeWatched(
    private var current: Int,
) {
    private val subscribers = mutableMapOf<FakeSubscription, WatchSink<Int>>()

    /** Every subscription made, in order, also the cancelled ones. */
    val subscriptions = mutableListOf<FakeSubscription>()

    /** How many subscribers the value has now. */
    val subscriberCount: Int get() = subscribers.size

    val flow = watchFlow(::subscribe)

    fun subscribe(sink: WatchSink<Int>): FakeSubscription {
        val subscription =
            object : FakeSubscription() {
                override fun cancel() {
                    super.cancel()
                    subscribers.remove(this)
                }
            }
        subscriptions += subscription
        subscribers[subscription] = sink
        sink.value(current)
        return subscription
    }

    fun set(value: Int) {
        current = value
        subscribers.values.toList().forEach { it.value(value) }
    }

    fun drop() {
        subscribers.values.toList().forEach { it.closed() }
    }
}

@OptIn(ExperimentalCoroutinesApi::class)
class WatchFlowTest {
    @Test
    fun theFirstItemIsTheCurrentValueAlsoLongAfterItsLastChange() =
        runTest {
            val watched = FakeWatched(1)
            watched.set(2)
            watched.set(3)

            assertEquals(3, watched.flow.first())
        }

    @Test
    fun aCollectorGetsTheCurrentValueAndThenEachChange() =
        runTest {
            val watched = FakeWatched(1)
            val seen = mutableListOf<Int>()
            val collector = launch { watched.flow.collect { seen += it } }
            runCurrent()
            assertEquals(listOf(1), seen)

            watched.set(2)
            runCurrent()
            watched.set(3)
            runCurrent()

            assertEquals(listOf(1, 2, 3), seen)
            collector.cancel()
        }

    @Test
    fun aSlowCollectorMissesTheValuesBetweenAndGetsTheLastOne() =
        runTest {
            val watched = FakeWatched(0)
            val seen = mutableListOf<Int>()
            val mayGoOn = CompletableDeferred<Unit>()
            val collector =
                launch {
                    watched.flow.collect {
                        seen += it
                        if (it == 0) mayGoOn.await()
                    }
                }
            runCurrent()
            assertEquals(listOf(0), seen)

            // The collector is still busy with the first item: each call returns all the same.
            (1..100).forEach(watched::set)
            mayGoOn.complete(Unit)
            runCurrent()

            assertEquals(listOf(0, 100), seen)
            collector.cancel()
        }

    @Test
    fun aCollectorThatStopsReleasesTheSubscription() =
        runTest {
            val watched = FakeWatched(1)
            assertEquals(0, watched.subscriberCount)
            val collector = launch { watched.flow.collect { } }
            runCurrent()
            assertEquals(1, watched.subscriberCount)

            collector.cancel()
            runCurrent()

            assertEquals(0, watched.subscriberCount)
            assertEquals(1, watched.subscriptions.single().cancelCount)
            assertTrue(watched.subscriptions.single().uniffiIsDestroyed)
        }

    @Test
    fun takingTheFirstItemReleasesTheSubscription() =
        runTest {
            val watched = FakeWatched(1)

            watched.flow.first()
            runCurrent()

            assertEquals(0, watched.subscriberCount)
            assertEquals(1, watched.subscriptions.single().cancelCount)
        }

    @Test
    fun eachCollectorHasItsOwnSubscription() =
        runTest {
            val watched = FakeWatched(1)
            val first = launch { watched.flow.collect { } }
            val second = launch { watched.flow.collect { } }
            runCurrent()
            assertEquals(2, watched.subscriberCount)

            first.cancel()
            runCurrent()

            assertEquals(1, watched.subscriberCount)
            assertEquals(listOf(1, 0), watched.subscriptions.map { it.cancelCount })
            second.cancel()
        }

    @Test
    fun theFlowCompletesAfterTheLastValueWhenTheRustSideDrops() =
        runTest {
            val watched = FakeWatched(1)
            val seen = mutableListOf<Int>()
            val collector = launch { watched.flow.toList(seen) }
            runCurrent()

            watched.set(2)
            watched.drop()
            runCurrent()

            assertTrue(collector.isCompleted)
            assertFalse(collector.isCancelled)
            assertEquals(listOf(1, 2), seen)
            assertEquals(1, watched.subscriptions.single().cancelCount)
        }

    @Test
    fun aFlowWhoseValueIsAlreadyGoneCompletesAtOnce() =
        runTest {
            val subscription = FakeSubscription()
            val gone =
                watchFlow<Int> { sink ->
                    sink.closed()
                    subscription
                }

            assertEquals(emptyList<Int>(), gone.toList())
            assertEquals(1, subscription.cancelCount)
        }

    @Test
    fun aRefusedSubscriptionFailsTheCollector() {
        val refused = watchFlow<Int> { throw ErrorCode.ChangingServer() }

        assertThrows(ErrorCode.ChangingServer::class.java) { runBlocking { refused.first() } }
    }

    @Test
    fun aCallThatComesAfterTheCollectorStoppedIsDropped() =
        runTest {
            lateinit var sink: WatchSink<Int>
            val subscription = FakeSubscription()
            val flow =
                watchFlow<Int> {
                    sink = it
                    it.value(1)
                    subscription
                }
            assertEquals(1, flow.first())
            runCurrent()
            assertEquals(1, subscription.cancelCount)

            // Rust may have started these before the cancel reached it: they return and change nothing.
            sink.value(2)
            sink.closed()
            runCurrent()

            assertEquals(1, subscription.cancelCount)
        }

    @Test
    fun aCallFromAnotherThreadDoesNotWaitForTheCollector() {
        val watched = FakeWatched(0)
        val seen = mutableListOf<Int>()
        runBlocking {
            val tookFirst = CompletableDeferred<Unit>()
            val tookLast = CompletableDeferred<Unit>()
            val collector =
                launch {
                    watched.flow.collect {
                        seen += it
                        if (it == 0) tookFirst.complete(Unit)
                        if (it == LAST) tookLast.complete(Unit)
                    }
                }
            tookFirst.await()
            // `join` blocks the only thread the collector runs on, so it cannot take an item
            // while the other thread calls: a call that waited for it would never return.
            thread(name = "gatuno-core") { (1..LAST).forEach(watched::set) }.join()
            // The limit only turns a lost last value into a failure instead of a hang.
            withTimeout(LIMIT) { tookLast.await() }
            collector.cancel()
        }

        // The collector was waiting for an item, so it may get one of the values between; it
        // gets them in order and it always gets the last one.
        assertEquals(0, seen.first())
        assertEquals(LAST, seen.last())
        assertEquals(seen.sorted().distinct(), seen)
    }

    private companion object {
        const val LAST = 100
        val LIMIT = 30.seconds
    }
}
