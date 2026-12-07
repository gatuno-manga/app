package com.gatuno.core.ids

/** The id of this device, a lowercase hyphenated UUID validated by the Rust core. */
@JvmInline
value class DeviceId(
    val value: String,
)
