package com.gatuno.features.bookrequests

import androidx.annotation.StringRes
import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFieldState
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.core.ffi.BookRequestRefusal
import com.gatuno.core.ffi.BookRequestSubmitFailure
import com.gatuno.designsystem.components.molecules.FormMessageKind

// What the form says of a typed failure (`REQ-G4`), over the fields and under each.

/** Why the request was not created. */
@StringRes
internal fun BookRequestSubmitFailure.noteRes(): Int =
    when (this) {
        BookRequestSubmitFailure.Offline -> R.string.book_requests_form_offline
        is BookRequestSubmitFailure.Refused -> R.string.book_requests_form_refused
        BookRequestSubmitFailure.Forbidden -> R.string.book_requests_form_forbidden
        BookRequestSubmitFailure.Unconfirmed -> R.string.book_requests_form_unconfirmed
        is BookRequestSubmitFailure.Other -> code.sentence(R.string.book_requests_form_failed)
    }

internal val BookRequestSubmitFailure.kind: FormMessageKind
    get() = if (this == BookRequestSubmitFailure.Offline) FormMessageKind.Unreachable else FormMessageKind.Error

/**
 * What is wrong with [field]: what the server refused, or else what the form found, which is said once
 * the user was there ([touched]). Null when there is nothing to say.
 */
@StringRes
internal fun BookRequestFormState.errorRes(
    field: BookRequestField,
    input: FieldInput,
): Int? {
    val refused = (error as? BookRequestSubmitFailure.Refused)?.of(field)
    return if (refused != null) field.refusedRes(refused) else field.wrongRes(of(field)).takeIf { input.touched }
}

private fun BookRequestSubmitFailure.Refused.of(field: BookRequestField): BookRequestRefusal? =
    when (field) {
        BookRequestField.TITLE -> title
        BookRequestField.URL -> url
        BookRequestField.REASON -> reason
    }

private fun BookRequestFormState.of(field: BookRequestField): BookRequestFieldState =
    when (field) {
        BookRequestField.TITLE -> titleState
        BookRequestField.URL -> urlState
        BookRequestField.REASON -> reasonState
    }

@StringRes
private fun BookRequestField.refusedRes(refusal: BookRequestRefusal): Int =
    when (refusal) {
        BookRequestRefusal.EMPTY -> wrongRes(BookRequestFieldState.EMPTY)
        BookRequestRefusal.TOO_LONG -> wrongRes(BookRequestFieldState.TOO_LONG)
        BookRequestRefusal.INVALID -> wrongRes(BookRequestFieldState.INVALID)
    } ?: R.string.book_requests_form_field_refused

@StringRes
private fun BookRequestField.wrongRes(state: BookRequestFieldState): Int? =
    when (state) {
        BookRequestFieldState.EMPTY -> emptyRes()
        BookRequestFieldState.INVALID -> R.string.book_requests_form_url_invalid.takeIf { this == BookRequestField.URL }
        BookRequestFieldState.TOO_LONG -> tooLongRes()
        BookRequestFieldState.VALID -> null
    }

@StringRes
private fun BookRequestField.emptyRes(): Int? =
    when (this) {
        BookRequestField.TITLE -> R.string.book_requests_form_title_required
        BookRequestField.URL -> R.string.book_requests_form_url_required
        BookRequestField.REASON -> null
    }

@StringRes
private fun BookRequestField.tooLongRes(): Int =
    when (this) {
        BookRequestField.TITLE -> R.string.book_requests_form_title_too_long
        BookRequestField.URL -> R.string.book_requests_form_url_too_long
        BookRequestField.REASON -> R.string.book_requests_form_reason_too_long
    }
