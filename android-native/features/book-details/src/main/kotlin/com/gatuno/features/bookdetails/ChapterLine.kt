package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsChapterKind
import com.gatuno.core.ffi.BookDetailsGroup
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsReading
import com.gatuno.designsystem.book.chapterNumberText

/** What the row of a chapter draws. Equal values draw the same row, whatever its download does. */
@Immutable
internal data class ChapterLine(
    val index: Double,
    val title: String?,
    val language: String,
    val kind: BookDetailsChapterKind,
    val mark: ChapterMark,
    /** Whether it is one of a group, whose heading says the number. */
    val grouped: Boolean = false,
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
    ChapterLine(index, title?.ifBlank { null }, languageCode, kind, mark(), group != BookDetailsGroup.Single)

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

/**
 * "Chapter 12", with the title of the chapter when it has one. In a group the heading says the number,
 * so the row says its title, or the language when it has none.
 */
@Composable
internal fun ChapterLine.heading(): String {
    if (grouped) return title ?: languageTitle(language, LocalConfiguration.current.locales[0])
    val label = stringResource(R.string.book_details_books_chapter_label, chapterNumberText(index))
    return if (title == null) label else "$label - $title"
}

/**
 * The chapter by its number, as its indicator and its options name it. Several rows of a group have
 * the number: the language tells them apart.
 */
@Composable
internal fun ChapterLine.numberName(): String {
    val number = stringResource(R.string.book_details_books_chapter_label, chapterNumberText(index))
    if (!grouped) return number
    val language = languageTitle(language, LocalConfiguration.current.locales[0])
    return stringResource(R.string.book_details_chapter_of_language, number, language)
}
