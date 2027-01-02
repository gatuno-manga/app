package com.gatuno.designsystem.error

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.R

/**
 * The string of a shared error code. The `when` is exhaustive, so a code added to the core
 * does not compile until it has a string here. The code itself is never shown.
 */
@StringRes
fun ErrorCode.messageRes(): Int =
    when (this) {
        is ErrorCode.Offline -> R.string.error_code_offline
        is ErrorCode.Transient -> R.string.error_code_transient
        is ErrorCode.Unauthorized -> R.string.error_code_unauthorized
        is ErrorCode.NoAccess -> R.string.error_code_no_access
        is ErrorCode.SessionEnded -> R.string.error_code_session_ended
        is ErrorCode.Validation -> R.string.error_code_validation
        is ErrorCode.TooManyRequests -> R.string.error_code_too_many_requests
        is ErrorCode.ServerException -> R.string.error_code_server_error
        is ErrorCode.NotFound -> R.string.error_code_not_found
        is ErrorCode.ChangingServer -> R.string.error_code_changing_server
        is ErrorCode.NoServer -> R.string.error_code_no_server
        is ErrorCode.Tls -> R.string.error_code_tls
    }

/**
 * The sentence of [code] when it says "too many requests", for a screen whose own sentence says
 * only that something could not be loaded; `null` for every other failure.
 */
@StringRes
fun throttledMessageRes(code: ErrorCode?): Int? = code?.takeIf { it is ErrorCode.TooManyRequests }?.messageRes()

/** The localized message of a shared error code. */
@Composable
fun errorMessage(code: ErrorCode): String = stringResource(code.messageRes())
