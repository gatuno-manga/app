package com.gatuno.core.config

/** The trash sibling of a wiped root: same parent, so the same filesystem. An absolute path, handed to Rust as is. */
@JvmInline
value class TrashDir(
    val value: String,
)
