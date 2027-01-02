package com.gatuno.features.bookdetails

import android.icu.text.MeasureFormat
import android.icu.text.NumberFormat
import android.icu.util.Measure
import android.icu.util.MeasureUnit
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.core.ffi.BookDetailsNotice
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ffi.ErrorCode
import java.util.Locale
import com.gatuno.designsystem.R as DesignR

private const val STEP = 1000.0

/** The state of a download in words (`DOWN-C2`). */
@Composable
internal fun BookDetailsDownload.label(): String =
    when (this) {
        is BookDetailsDownload.Running -> stringResource(R.string.book_details_books_download_status_running, percent)
        else -> stringResource(labelRes)
    }

@get:StringRes
private val BookDetailsDownload.labelRes: Int
    get() =
        when (this) {
            BookDetailsDownload.NotDownloaded -> R.string.book_details_books_download_status_none
            BookDetailsDownload.Queued -> R.string.book_details_books_download_status_queued
            BookDetailsDownload.WaitingForUnmeteredNetwork -> R.string.book_details_books_download_status_waiting_wifi
            BookDetailsDownload.WaitingForConnection -> R.string.book_details_books_download_status_waiting_connection
            is BookDetailsDownload.Running -> R.string.book_details_books_download_status_running
            BookDetailsDownload.Paused -> R.string.book_details_books_download_status_paused
            is BookDetailsDownload.Failed -> R.string.book_details_books_download_status_failed
            BookDetailsDownload.Done -> R.string.book_details_books_download_status_done
        }

/** What the tap does, for a screen reader (`DOWN-A1`): "double tap to …". */
@get:StringRes
internal val BookDetailsTap.hint: Int
    get() =
        when (this) {
            is BookDetailsTap.Ask -> action.hint
            is BookDetailsTap.FailedOptions, is BookDetailsTap.DoneOptions ->
                R.string.book_details_books_download_hint_options
        }

@get:StringRes
private val BookDetailsAction.hint: Int
    get() =
        when (this) {
            BookDetailsAction.DOWNLOAD, BookDetailsAction.RETRY -> R.string.book_details_books_download_hint_download
            BookDetailsAction.PAUSE -> R.string.book_details_books_download_hint_pause
            BookDetailsAction.RESUME -> R.string.book_details_books_download_hint_resume
            BookDetailsAction.DELETE -> R.string.book_details_books_download_hint_options
        }

/** Why a download failed (`DOWN-C6`). Every reason has a text of its own. */
@get:StringRes
internal val BookDetailsDownloadFailure.message: Int
    get() =
        when (this) {
            BookDetailsDownloadFailure.SIGN_IN_AGAIN -> R.string.book_details_books_download_error_sign_in
            BookDetailsDownloadFailure.STORAGE_FULL -> R.string.book_details_books_download_error_storage_full
            BookDetailsDownloadFailure.NOT_FOUND -> R.string.book_details_books_download_error_not_found
            BookDetailsDownloadFailure.NO_ACCESS -> R.string.book_details_books_download_error_no_access
            BookDetailsDownloadFailure.TIMED_OUT -> R.string.book_details_books_download_error_timed_out
            BookDetailsDownloadFailure.SERVER -> R.string.book_details_books_download_error_server
            BookDetailsDownloadFailure.UNKNOWN -> R.string.book_details_books_download_error_unknown
        }

/** What there is to say of an action that did not do all it was asked; null when it needs no words. */
@Composable
internal fun BookDetailsNotice.text(): String? =
    when (this) {
        BookDetailsNotice.SignInNeeded -> stringResource(R.string.book_details_books_download_sign_in_required)
        BookDetailsNotice.ServerNeeded -> stringResource(DesignR.string.book_actions_download_offline)
        is BookDetailsNotice.Incomplete -> stringResource(R.string.book_details_books_download_action_failed)
        is BookDetailsNotice.ListCutShort ->
            stringResource(DesignR.string.book_actions_download_cut_short, listed.toInt(), total.toInt())
        is BookDetailsNotice.Shared ->
            when (code) {
                // The shell covers the app, or there is another user now.
                is ErrorCode.ChangingServer, is ErrorCode.SessionEnded -> null
                else -> stringResource(R.string.book_details_books_download_action_failed)
            }
    }

/** "34.2 MB", in the language of the app. */
@Composable
@ReadOnlyComposable
internal fun sizeText(bytes: ULong): String = sizeText(bytes, LocalConfiguration.current.locales[0])

internal fun sizeText(
    bytes: ULong,
    locale: Locale,
): String {
    val units = listOf(MeasureUnit.KILOBYTE, MeasureUnit.MEGABYTE, MeasureUnit.GIGABYTE)
    var size = bytes.toDouble() / STEP
    var unit = 0
    // 999.95 is written as 1000.0, which is 1 of the next unit.
    while (size >= STEP - ROUNDED_UP && unit < units.lastIndex) {
        size /= STEP
        unit++
    }
    val number = NumberFormat.getInstance(locale).apply { maximumFractionDigits = 1 }
    return MeasureFormat
        .getInstance(locale, MeasureFormat.FormatWidth.SHORT, number)
        .formatMeasures(Measure(size, units[unit]))
}

private const val ROUNDED_UP = 0.05
