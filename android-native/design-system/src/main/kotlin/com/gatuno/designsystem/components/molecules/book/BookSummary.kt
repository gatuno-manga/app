package com.gatuno.designsystem.components.molecules.book

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.ImageResource

/**
 * What a book molecule draws, as plain data: the [title], the [kind] (null when the server gave
 * none, which draws no badge), the [cover] resource (null for a book with no cover), the
 * [blurhash] that shows while the cover loads and the [description] that only the list row shows.
 */
@Immutable
data class BookSummary(
    val title: String,
    val kind: BookKind?,
    val cover: ImageResource?,
    val blurhash: String? = null,
    val description: String? = null,
)
