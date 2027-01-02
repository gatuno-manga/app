package com.gatuno.features.bookrequests

import androidx.annotation.StringRes
import com.gatuno.core.ffi.BookRequestFailure
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.error.messageRes

// What the screens say of a typed failure (`REQ-G4`). No code is ever shown.

/** The sentence of the page that could not load. */
@StringRes
internal fun BookRequestFailure.loadFailedRes(): Int = sentence(R.string.book_requests_load_failed)

/** The sentence over the requests that could not be loaded again. */
@StringRes
internal fun BookRequestFailure.refreshFailedRes(): Int = sentence(R.string.book_requests_refresh_failed)

/** The sentence under the requests when the next ones did not load. */
@StringRes
internal fun BookRequestFailure.moreFailedRes(): Int = sentence(R.string.book_requests_more_failed)

@StringRes
private fun BookRequestFailure.sentence(
    @StringRes general: Int,
): Int =
    when (this) {
        BookRequestFailure.Offline -> R.string.book_requests_offline
        BookRequestFailure.Forbidden -> R.string.book_requests_forbidden
        is BookRequestFailure.Other -> code.sentence(general)
    }

/** [general] for a code that says no more than that; the shared offline string speaks of saved data. */
@StringRes
internal fun ErrorCode.sentence(
    @StringRes general: Int,
): Int = if (this is ErrorCode.Transient || this is ErrorCode.Offline) general else messageRes()
