package com.gatuno.features.authentication.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsFailure
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.CertificateErrorView
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.FormMessageKind
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.features.authentication.messageKind
import com.gatuno.features.authentication.settingsFailureMessage

/** The status could not be read, with a retry (`SET-O3`). It stays while the retry runs. */
@Composable
internal fun UnavailableSection(
    state: MfaSettingsState,
    onRetry: () -> Unit,
    onRestart: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val retry = if (state.activity == MfaSettingsActivity.IDLE) ButtonState.Enabled else ButtonState.Loading
    val failure = state.failure ?: MfaSettingsFailure.Other(SignInFailure.Unexpected)
    val message = settingsFailureMessage(failure, state.phase)
    if (failure.messageKind() == FormMessageKind.Unreachable) {
        OfflineEmptyView(message, onRetry, modifier, retry)
    } else if (failure.isUntrustedCertificate()) {
        CertificateErrorView(message, onRetry, onRestart, modifier, retry)
    } else {
        ErrorView(message, onRetry, modifier, retry)
    }
}

private fun MfaSettingsFailure.isUntrustedCertificate(): Boolean {
    val request = (this as? MfaSettingsFailure.Other)?.failure
    return (request as? SignInFailure.Failed)?.code is ErrorCode.Tls
}
