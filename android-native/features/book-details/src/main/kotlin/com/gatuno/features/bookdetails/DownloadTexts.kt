package com.gatuno.features.bookdetails

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsNotice
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.R as DesignR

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

/** What there is to say of an action that did not do all it was asked; null when it needs no words. */
@Composable
internal fun BookDetailsNotice.text(): String? =
    when (this) {
        BookDetailsNotice.SignInNeeded -> stringResource(R.string.book_details_books_download_sign_in_required)
        BookDetailsNotice.ServerNeeded -> stringResource(DesignR.string.book_actions_download_offline)
        is BookDetailsNotice.Incomplete -> stringResource(DesignR.string.downloads_action_failed)
        is BookDetailsNotice.ListCutShort ->
            stringResource(DesignR.string.book_actions_download_cut_short, listed.toInt(), total.toInt())
        is BookDetailsNotice.Shared ->
            when (code) {
                // The shell covers the app, or there is another user now.
                is ErrorCode.ChangingServer, is ErrorCode.SessionEnded -> null
                else -> stringResource(DesignR.string.downloads_action_failed)
            }
    }
