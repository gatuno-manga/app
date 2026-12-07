package com.gatuno.core.config

/** The path of the settings file. Kept on a server change. An absolute path, handed to Rust as is. */
@JvmInline
value class SettingsFile(
    val value: String,
)
