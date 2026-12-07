package com.gatuno.core.config

/** The directory of the downloads. A wiped root. An absolute path, handed to Rust as is. */
@JvmInline
value class DownloadDir(
    val value: String,
)
