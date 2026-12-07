package com.gatuno.core.ids

/** The id of a book, a lowercase hyphenated UUID validated by the Rust core. */
@JvmInline
value class BookId(
    val value: String,
)
