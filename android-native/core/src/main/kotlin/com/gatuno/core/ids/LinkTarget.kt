package com.gatuno.core.ids

/** The target of a link in a text chapter: an `http` or `https` URL checked and normalised by the Rust core. */
@JvmInline
value class LinkTarget(
    val value: String,
)
