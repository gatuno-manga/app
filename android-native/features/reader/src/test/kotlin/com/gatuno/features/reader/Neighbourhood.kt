package com.gatuno.features.reader

import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.core.ids.ChapterId

internal val PREVIOUS = ChapterId("323e4567-e89b-12d3-a456-426614174000")
internal val NEXT = ChapterId("423e4567-e89b-12d3-a456-426614174000")

/** A chapter of [pages] pages, opened at [startPage], between [PREVIOUS] and [NEXT]. */
internal fun between(
    type: ReaderContentType = ReaderContentType.IMAGE,
    pages: Int = 19,
    startPage: Int = 11,
): ReaderChapter =
    chapter(type).copy(
        pages = List(pages) { ReaderPage(it.toUInt(), null, null, null) },
        startPage = startPage.toUInt(),
        previous = ReaderNeighbour.Available(PREVIOUS),
        next = ReaderNeighbour.Available(NEXT),
    )
