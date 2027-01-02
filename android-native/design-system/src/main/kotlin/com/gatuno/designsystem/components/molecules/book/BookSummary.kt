package com.gatuno.designsystem.components.molecules.book

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.CardReading
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.book.CoverSpot

/**
 * What a book molecule draws, as plain data: the [title], the [kind] (null when the server gave
 * none, which draws no badge), the [cover] resource (null for a book with no cover), the
 * [blurhash] that shows while the cover loads and the [description] that only the list row shows. With
 * a [spot], the cover moves from the card to the details of the book that a tap opens. The
 * [reading] says how far the reader is, on the card and in a bar on the cover; null for a book with
 * no progress.
 */
@Immutable
data class BookSummary(
    val title: String,
    val kind: BookKind?,
    val cover: ImageResource?,
    val blurhash: String? = null,
    val description: String? = null,
    val spot: CoverSpot? = null,
    val reading: CardReading? = null,
)
