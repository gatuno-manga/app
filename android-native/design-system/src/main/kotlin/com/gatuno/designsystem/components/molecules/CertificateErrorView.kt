package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * The [ErrorView] of a certificate that is not trusted, and of no other failure. The app reads the
 * certificates of the device once per process (#924), so it says to install the certificate first
 * and offers the restart beside the retry. [message] is the sentence of the failure.
 */
@Composable
fun CertificateErrorView(
    message: String,
    onRetry: () -> Unit,
    onRestart: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
) {
    CenteredMessage(modifier) {
        Text(
            text = message + " " + stringResource(R.string.error_tls_install),
            modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(GatunoSpacing.lg))
        AppButton(ButtonLabel(stringResource(R.string.error_retry)), onRetry, state = retry)
        Spacer(Modifier.height(GatunoSpacing.lg))
        AppOutlinedButton(ButtonLabel(stringResource(R.string.error_restart)), onRestart)
    }
}
