package com.gatuno.core.ids

/** A link the Rust core checked: an `http` or `https` URL with a host and no user name in it. */
@JvmInline
value class LinkTarget(
    val value: String,
)
