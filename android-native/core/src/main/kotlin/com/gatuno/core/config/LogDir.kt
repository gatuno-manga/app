package com.gatuno.core.config

/** The directory of the log files. A wiped root. An absolute path, handed to Rust as is. */
@JvmInline
value class LogDir(
    val value: String,
)
