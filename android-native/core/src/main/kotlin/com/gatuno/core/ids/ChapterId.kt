package com.gatuno.core.ids

/** The id of a chapter, a lowercase hyphenated UUID validated by the Rust core. */
@JvmInline
value class ChapterId(
    val value: String,
)
