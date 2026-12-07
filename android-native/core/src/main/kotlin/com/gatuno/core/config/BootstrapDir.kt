package com.gatuno.core.config

/** The directory of the bootstrap file. Kept on a server change. An absolute path, handed to Rust as is. */
@JvmInline
value class BootstrapDir(
    val value: String,
)
