package com.gatuno.core.device

/**
 * Milliseconds since boot as `SystemClock.elapsedRealtime()` reads them. The lifecycle value
 * carries it, so "time away" does not depend on the wall clock.
 */
@JvmInline
value class ElapsedRealtime(
    val value: ULong,
)
