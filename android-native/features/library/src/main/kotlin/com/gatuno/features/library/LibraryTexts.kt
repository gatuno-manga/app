package com.gatuno.features.library

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsRemoval
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.DownloadsStanding
import com.gatuno.designsystem.download.sizeText

/** The title, or what stands for that of a book this device has no more. */
@Composable
internal fun titleText(title: String?): String = title ?: stringResource(R.string.library_untitled)

/** "117 of 120 chapters · 4.8 GB"; the size only when a file is there. */
@Composable
internal fun DownloadsBook.countText(): String {
    val total = total?.toInt()
    val chapters =
        if (total == null) {
            chaptersText(done.toInt())
        } else {
            pluralStringResource(R.plurals.library_chapters_of, total, total, done.toInt())
        }
    return withSize(chapters, bytes)
}

/** "117 chapters · 4.8 GB": what a delete takes away. */
@Composable
internal fun DownloadsRemoval.text(): String = withSize(chaptersText(chapters.toInt()), bytes)

/** "12 books · 12.6 GB". */
@Composable
internal fun DownloadsRemoval.booksText(): String = withSize(booksText(books.toInt()), bytes)

@Composable
internal fun booksText(books: Int): String = pluralStringResource(R.plurals.library_books, books, books)

@Composable
private fun chaptersText(chapters: Int): String = pluralStringResource(R.plurals.library_chapters, chapters, chapters)

@Composable
private fun withSize(
    text: String,
    bytes: ULong,
): String = if (bytes == 0uL) text else stringResource(R.string.library_portion, text, sizeText(bytes))

/** The one thing a row says beside its counts; null when every chapter is done. */
@Composable
internal fun DownloadsStanding.text(): String? =
    when (this) {
        is DownloadsStanding.Downloading -> stringResource(R.string.library_row_downloading, chapters.toInt())
        is DownloadsStanding.Queued -> stringResource(R.string.library_row_queued, chapters.toInt())
        is DownloadsStanding.WaitingForUnmeteredNetwork ->
            stringResource(R.string.library_row_waiting_wifi, chapters.toInt())
        is DownloadsStanding.WaitingForConnection ->
            stringResource(R.string.library_row_waiting_connection, chapters.toInt())
        is DownloadsStanding.Failed -> failedText(chapters)
        is DownloadsStanding.Paused -> pausedText(chapters)
        DownloadsStanding.Settled -> null
    }

@Composable
internal fun failedText(chapters: UInt): String =
    pluralStringResource(R.plurals.library_row_failed, chapters.toInt(), chapters.toInt())

@Composable
internal fun pausedText(chapters: UInt): String =
    pluralStringResource(R.plurals.library_row_paused, chapters.toInt(), chapters.toInt())

@get:StringRes
internal val DownloadsSort.text: Int
    get() =
        when (this) {
            DownloadsSort.LARGEST -> R.string.library_sort_largest
            DownloadsSort.TITLE -> R.string.library_sort_title
            DownloadsSort.NEWEST -> R.string.library_sort_newest
        }
