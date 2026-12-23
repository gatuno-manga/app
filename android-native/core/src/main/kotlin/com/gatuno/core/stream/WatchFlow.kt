package com.gatuno.core.stream

import com.gatuno.core.ffi.Subscription
import kotlinx.coroutines.channels.ProducerScope
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.conflate

/**
 * A watchable value of the Rust core as a cold [Flow] (#381). [subscribe] makes the generated
 * `subscribe…` call with a listener that forwards to the [WatchSink] it is given, and returns
 * the [Subscription] of that call. Each collector has its own subscription.
 *
 * - The first item is the current value, also when it last changed long before; then come the
 *   changes.
 * - Rust calls the listener on a thread of its runtime. The call only puts the value in a
 *   one-item buffer that keeps the newest, so it never waits for the collector: a slow
 *   collector misses the values in between and always gets the last one.
 * - A collector that stops cancels the subscription, which releases it on the Rust side.
 * - The flow completes when the Rust side says the value is gone, after the last value.
 * - When Rust refuses the subscription, the collector fails with the `ErrorCode` it threw.
 *
 * A listener never calls the `Core` accessor: it has nothing to ask, the value is its argument.
 */
fun <T> watchFlow(subscribe: (WatchSink<T>) -> Subscription): Flow<T> =
    callbackFlow {
        val subscription = subscribe(ChannelSink(this))
        awaitClose {
            subscription.cancel()
            // Frees the Rust handle now instead of at some later garbage collection.
            subscription.close()
        }
    }.conflate()

/** Puts each value in the channel of the flow. The channel is conflated, so no call waits. */
private class ChannelSink<T>(
    private val channel: ProducerScope<T>,
) : WatchSink<T> {
    override fun value(value: T) {
        // Fails only when the collector is gone, and then the value has nowhere to go.
        channel.trySend(value)
    }

    override fun closed() {
        channel.close()
    }
}
