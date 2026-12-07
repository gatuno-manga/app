package com.gatuno.core.ids

/** The session generation; the Rust core bumps it when a session ends. */
@JvmInline
value class Generation(
    val value: ULong,
)
