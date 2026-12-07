package com.gatuno.core.config

/** The directory of the cover store. A wiped root. An absolute path, handed to Rust as is. */
@JvmInline
value class CoverDir(
    val value: String,
)
