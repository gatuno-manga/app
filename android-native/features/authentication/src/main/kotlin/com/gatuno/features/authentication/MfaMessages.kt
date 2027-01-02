package com.gatuno.features.authentication

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.MfaChallengeFailure
import com.gatuno.core.ffi.MfaCodeFieldError
import com.gatuno.core.ffi.MfaSettingsFailure
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.designsystem.components.molecules.FormMessageKind
import com.gatuno.designsystem.R as DesignR

@StringRes
internal fun MfaCodeFieldError.messageRes(): Int =
    when (this) {
        MfaCodeFieldError.MISSING -> R.string.authentication_mfa_code_required
        MfaCodeFieldError.MALFORMED -> R.string.authentication_mfa_error_invalid_code
    }

/** The error under the field of the challenge: a code that was not sent, or a wrong one (`AUTH-C10`). */
@StringRes
internal fun ChallengeForm.fieldErrorRes(): Int? =
    codeError?.messageRes()
        ?: R.string.authentication_mfa_error_invalid_code.takeIf { failure == MfaChallengeFailure.WrongCode }

/** The failure of the challenge that belongs to no field; null for one the screen does not tell. */
internal fun ChallengeForm.formFailure(): SignInFailure? = (failure as? MfaChallengeFailure.Other)?.failure

/**
 * The message of a failure of a request that carried a code. It is the one of the sign-in form but
 * where that speaks of the email and the password, and a code that was sent is not sent again.
 */
@Composable
internal fun codeFailureMessage(failure: SignInFailure): String =
    when (failure) {
        SignInFailure.InvalidCredentials, SignInFailure.Rejected ->
            stringResource(R.string.authentication_mfa_error_unknown)
        SignInFailure.NoAnswer -> stringResource(R.string.authentication_mfa_error_code_used)
        is SignInFailure.RateLimited, SignInFailure.Offline, SignInFailure.Unexpected, SignInFailure.NotStored,
        SignInFailure.Superseded, is SignInFailure.Failed,
        -> failureMessage(failure)
    }

/** The error under the code field of a set-up. */
@StringRes
internal fun MfaSettingsState.fieldErrorRes(): Int? =
    codeError?.messageRes()
        ?: R.string.authentication_mfa_error_invalid_code.takeIf { failure == MfaSettingsFailure.WrongCode }

/** The message of the settings page for what [failure] left it with, in the phase [phase]. */
@Composable
internal fun settingsFailureMessage(
    failure: MfaSettingsFailure,
    phase: MfaSettingsPhase,
): String =
    when (failure) {
        MfaSettingsFailure.NotSignedIn -> stringResource(DesignR.string.error_code_unauthorized)
        MfaSettingsFailure.WrongCode -> stringResource(R.string.authentication_mfa_error_invalid_code)
        MfaSettingsFailure.CodesNotSeen -> stringResource(R.string.authentication_mfa_codes_not_seen)
        MfaSettingsFailure.AlreadyOn -> stringResource(R.string.authentication_mfa_already_on)
        is MfaSettingsFailure.Other -> requestFailureMessage(failure.failure, phase)
    }

@Composable
private fun requestFailureMessage(
    failure: SignInFailure,
    phase: MfaSettingsPhase,
): String =
    when {
        phase == MfaSettingsPhase.Setup && failure.mayHaveWorked() ->
            stringResource(R.string.authentication_mfa_setup_in_doubt)
        failure.isOfThePage() -> stringResource(R.string.authentication_mfa_error_unknown)
        else -> failureMessage(failure)
    }

/** Whether the server may have turned the second factor on: the backup codes were then never shown. */
private fun SignInFailure.mayHaveWorked(): Boolean =
    this == SignInFailure.NoAnswer ||
        this == SignInFailure.Unexpected ||
        (this is SignInFailure.Failed && code is ErrorCode.ServerException)

/**
 * Whether the text of the sign-in form would mislead here: the core has read the status again since,
 * which renews an access token the server refused, so another try is the answer.
 */
private fun SignInFailure.isOfThePage(): Boolean =
    this == SignInFailure.InvalidCredentials ||
        this == SignInFailure.Rejected ||
        this == SignInFailure.Superseded ||
        (this is SignInFailure.Failed && code is ErrorCode.Unauthorized)

internal fun MfaSettingsFailure.messageKind(): FormMessageKind =
    (this as? MfaSettingsFailure.Other)?.failure?.messageKind() ?: FormMessageKind.Error
