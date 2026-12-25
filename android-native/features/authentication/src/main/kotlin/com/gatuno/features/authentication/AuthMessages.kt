package com.gatuno.features.authentication

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ConfirmationFieldError
import com.gatuno.core.ffi.EmailFieldError
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.NewPasswordFieldError
import com.gatuno.core.ffi.PasswordFieldError
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.designsystem.components.molecules.FormMessageKind
import com.gatuno.designsystem.error.messageRes

private const val SECONDS_PER_MINUTE = 60

// Every `when` here is exhaustive: a case added in Rust does not compile without a string.

@StringRes
internal fun EmailFieldError.messageRes(): Int =
    when (this) {
        EmailFieldError.MISSING -> R.string.authentication_auth_email_error
        EmailFieldError.MALFORMED -> R.string.authentication_auth_email_invalid
    }

@StringRes
internal fun PasswordFieldError.messageRes(): Int =
    when (this) {
        PasswordFieldError.MISSING -> R.string.authentication_auth_password_error
        PasswordFieldError.TOO_SHORT -> R.string.authentication_auth_password_too_short
    }

@StringRes
internal fun NewPasswordFieldError.messageRes(): Int =
    when (this) {
        NewPasswordFieldError.MISSING -> R.string.authentication_auth_password_error
        NewPasswordFieldError.TOO_SHORT -> R.string.authentication_auth_password_too_short
        NewPasswordFieldError.NO_UPPERCASE -> R.string.authentication_auth_password_no_uppercase
        NewPasswordFieldError.NO_LOWERCASE -> R.string.authentication_auth_password_no_lowercase
        NewPasswordFieldError.NO_DIGIT -> R.string.authentication_auth_password_no_number
        NewPasswordFieldError.NO_SYMBOL -> R.string.authentication_auth_password_no_symbol
    }

@StringRes
internal fun ConfirmationFieldError.messageRes(): Int =
    when (this) {
        ConfirmationFieldError.MISSING -> R.string.authentication_auth_confirm_password_error
        ConfirmationFieldError.MISMATCH -> R.string.authentication_auth_passwords_do_not_match
    }

/** The message of a failure (`AUTH-C5`, `AUTH-G3`): chosen by its code, never the text of the server. */
@Composable
internal fun failureMessage(failure: SignInFailure): String =
    when (failure) {
        SignInFailure.InvalidCredentials -> stringResource(R.string.authentication_form_error_invalid_credentials)
        is SignInFailure.RateLimited -> rateLimitMessage(failure.waitSeconds)
        SignInFailure.Rejected -> stringResource(R.string.authentication_form_error_rejected)
        SignInFailure.Offline -> stringResource(R.string.authentication_form_error_offline)
        SignInFailure.NoAnswer -> stringResource(R.string.authentication_form_error_no_answer)
        SignInFailure.Unexpected -> stringResource(R.string.authentication_form_error_unexpected)
        SignInFailure.NotStored -> stringResource(R.string.authentication_form_error_not_stored)
        SignInFailure.Superseded -> stringResource(R.string.authentication_form_error_superseded)
        is SignInFailure.Failed -> stringResource(failure.code.formMessageRes())
    }

/**
 * The wait of a 429 in whole minutes, rounded up. The api blocks for a minute, which is also the
 * text when it names no wait. The text does not count down, so it is announced once.
 */
@Composable
private fun rateLimitMessage(waitSeconds: ULong?): String {
    val minutes = ((waitSeconds?.toInt() ?: 0) + SECONDS_PER_MINUTE - 1) / SECONDS_PER_MINUTE
    return if (minutes > 1) {
        stringResource(R.string.authentication_form_error_rate_limited_minutes, minutes)
    } else {
        stringResource(R.string.authentication_form_error_rate_limited)
    }
}

/** The shared text of a code, but for offline: that one speaks of saved data, and a form has none. */
@StringRes
private fun ErrorCode.formMessageRes(): Int =
    if (this is ErrorCode.Offline) R.string.authentication_form_error_offline else messageRes()

internal fun SignInFailure.messageKind(): FormMessageKind {
    val unreachable = this == SignInFailure.Offline || (this is SignInFailure.Failed && code is ErrorCode.Offline)
    return if (unreachable) FormMessageKind.Unreachable else FormMessageKind.Error
}
