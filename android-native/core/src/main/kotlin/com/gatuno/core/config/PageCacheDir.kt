package com.gatuno.core.config

/** The directory of the page cache. A wiped root. An absolute path, handed to Rust as is. */
@JvmInline
value class PageCacheDir(
    val value: String,
)
