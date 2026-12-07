package com.gatuno.core.config

/** The directory of every SQLite file. A wiped root. An absolute path, handed to Rust as is. */
@JvmInline
value class StoreDir(
    val value: String,
)
