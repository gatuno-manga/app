package com.gatuno.features.reader

import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderSource
import com.gatuno.core.ids.BookId
import com.gatuno.core.ids.ChapterId

internal const val CHAPTER = "123e4567-e89b-12d3-a456-426614174000"

internal fun chapter(
    type: ReaderContentType = ReaderContentType.IMAGE,
    body: ReaderBody = ReaderBody.Pages,
) = ReaderChapter(
    chapterId = ChapterId(CHAPTER),
    bookId = BookId("223e4567-e89b-12d3-a456-426614174000"),
    title = "Chapter 1",
    contentType = type,
    source = ReaderSource.ONLINE,
    bookTitle = "Book",
    number = "1",
    pages = emptyList(),
    startPage = 0u,
    previous = ReaderNeighbour.None,
    next = ReaderNeighbour.None,
    body = body,
    scanGroups = emptyList(),
    nextName = null,
)
