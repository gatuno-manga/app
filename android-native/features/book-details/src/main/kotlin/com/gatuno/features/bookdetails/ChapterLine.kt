package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsChapterKind
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsReading

/** What the row of a chapter draws. Equal values draw the same row, whatever its download does. */
@Immutable
internal data class ChapterLine(
    val number: String,
    val title: String?,
    val language: String,
    val kind: BookDetailsChapterKind,
    val mark: ChapterMark,
)

/** How far a chapter was read, or why it cannot be. */
@Immutable
internal sealed interface ChapterMark {
    data object Unread : ChapterMark

    /** Left at [page], counted from 1. */
    data class Started(
        val page: Long,
    ) : ChapterMark

    data object Read : ChapterMark

    data object Completed : ChapterMark

    /** The server is still processing it. */
    data object Processing : ChapterMark

    /** The server failed to process it. */
    data object ProcessingFailed : ChapterMark
}

internal val ChapterMark.opens: Boolean
    get() = this != ChapterMark.Processing && this != ChapterMark.ProcessingFailed

internal fun BookDetailsChapter.line(): ChapterLine =
    ChapterLine(numberText(index), title?.ifBlank { null }, languageCode, kind, mark())

private fun BookDetailsChapter.mark(): ChapterMark =
    when (openable) {
        BookDetailsOpenable.PROCESSING -> ChapterMark.Processing
        BookDetailsOpenable.PROCESSING_FAILED -> ChapterMark.ProcessingFailed
        BookDetailsOpenable.READY ->
            when (reading) {
                BookDetailsReading.UNREAD -> ChapterMark.Unread
                // The core counts pages from 0.
                BookDetailsReading.STARTED -> ChapterMark.Started(openAt.toLong() + 1)
                BookDetailsReading.READ -> ChapterMark.Read
                BookDetailsReading.COMPLETED -> ChapterMark.Completed
            }
    }

/** A whole index without decimals, and any other as it is: chapter 10.5 is between 10 and 11. */
private fun numberText(index: Double): String {
    val whole = index.toLong()
    return if (index == whole.toDouble()) whole.toString() else index.toString()
}

/** "Chapter 12", with the title of the chapter when it has one. */
@Composable
internal fun ChapterLine.heading(): String {
    val label = stringResource(R.string.book_details_books_chapter_label, number)
    return if (title == null) label else "$label - $title"
}
