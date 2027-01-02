package com.gatuno.features.library

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.core.ffi.DownloadsAttention
import com.gatuno.core.ffi.DownloadsNow
import com.gatuno.core.ffi.DownloadsPhase
import com.gatuno.designsystem.download.message

private const val WHOLE = 100L

@Composable
internal fun DownloadsNow.titleText(): String {
    val title =
        when (phase) {
            DownloadsPhase.DOWNLOADING -> R.plurals.library_now_downloading
            DownloadsPhase.QUEUED -> R.plurals.library_now_queued
            DownloadsPhase.WAITING_FOR_UNMETERED_NETWORK, DownloadsPhase.WAITING_FOR_CONNECTION ->
                R.plurals.library_now_waiting
            DownloadsPhase.PAUSED -> R.plurals.library_now_paused
        }
    return pluralStringResource(title, chapters.toInt(), chapters.toInt())
}

/** "11 queued, from 2 books", or the books alone. */
@Composable
internal fun DownloadsNow.booksText(): String =
    if (behind == 0u) {
        ofBooks(books.toInt())
    } else {
        pluralStringResource(R.plurals.library_behind_of_books, books.toInt(), books.toInt(), behind.toInt())
    }

@Composable
private fun ofBooks(books: Int): String = pluralStringResource(R.plurals.library_of_books, books, books)

/** What the queue waits for, or how many files arrived; null while neither is known. */
@Composable
internal fun DownloadsNow.progressText(): String? =
    when {
        phase == DownloadsPhase.WAITING_FOR_UNMETERED_NETWORK -> stringResource(R.string.library_waiting_wifi)
        phase == DownloadsPhase.WAITING_FOR_CONNECTION -> stringResource(R.string.library_waiting_connection)
        planned == 0u -> null
        else -> pluralStringResource(R.plurals.library_files, planned.toInt(), planned.toInt(), finished.toInt())
    }

/** The files that arrived, of 100; null until the files are known. */
internal val DownloadsNow.percent: Int?
    get() = if (planned == 0u) null else (finished.toLong() * WHOLE / planned.toLong()).toInt()

/** Of which book the chapters are, and why they failed, as far as there is one of each. */
@Composable
internal fun DownloadsAttention.whyText(): String {
    val title = title
    val why = reason?.let { stringResource(it.message) }
    return when {
        why == null -> title ?: ofBooks(books.toInt())
        // It is of the device, not of the book.
        reason == BookDetailsDownloadFailure.STORAGE_FULL || title == null -> why
        else -> stringResource(R.string.library_failed_of, title, why.inASentence())
    }
}

/** A sentence that goes on after a colon. */
@Composable
private fun String.inASentence(): String {
    val locale = LocalConfiguration.current.locales[0]
    return replaceFirstChar { it.lowercase(locale) }
}

@Composable
internal fun DownloadsAttention.titleText(): String =
    pluralStringResource(R.plurals.library_failed_chapters, chapters.toInt(), chapters.toInt())
