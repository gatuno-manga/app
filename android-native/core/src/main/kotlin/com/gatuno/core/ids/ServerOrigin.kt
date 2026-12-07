package com.gatuno.core.ids

/** The configured server's origin (scheme, host, optional port), normalised by the Rust core. */
@JvmInline
value class ServerOrigin(
    val value: String,
)
