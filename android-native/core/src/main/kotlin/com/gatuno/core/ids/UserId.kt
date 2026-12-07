package com.gatuno.core.ids

/** The id of a user account, a lowercase hyphenated UUID validated by the Rust core. */
@JvmInline
value class UserId(
    val value: String,
)
