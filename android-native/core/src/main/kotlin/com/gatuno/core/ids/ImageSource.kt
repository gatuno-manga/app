package com.gatuno.core.ids

/**
 * The reference of an image in a text chapter, checked and normalised by the Rust core: an `http` or `https` URL, or a
 * plain relative reference. Compose never fetches it; the image atom asks Rust to resolve it to a file.
 */
@JvmInline
value class ImageSource(
    val value: String,
)
