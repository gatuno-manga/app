package com.gatuno.core.stream

/**
 * Where the listener of a generated `subscribe…` call hands on what Rust tells it. Both calls
 * return at once, from any thread, and never throw.
 */
interface WatchSink<in T> {
    /** One value: the current one first, then each change. */
    fun value(value: T)

    /** The value is gone for good on the Rust side: nothing follows. */
    fun closed()
}
