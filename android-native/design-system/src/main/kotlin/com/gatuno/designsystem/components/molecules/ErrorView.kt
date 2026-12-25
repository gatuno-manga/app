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
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * A full-screen error with a retry action and, when [onBack] is given, a back action. Without
 * [onBack] no back button is drawn, for screens that already have a back bar. [retry] is
 * [ButtonState.Loading] while the retry's work runs. The message is announced when it appears.
 */
@Composable
fun ErrorView(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
    onBack: (() -> Unit)? = null,
) {
    CenteredMessage(modifier) {
        Text(
            text = message,
            // On the text itself: a live region is announced only by the node that holds the text.
            modifier = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(GatunoSpacing.lg))
        AppButton(ButtonLabel(stringResource(R.string.error_retry)), onRetry, state = retry)
        if (onBack != null) {
            Spacer(Modifier.height(GatunoSpacing.lg))
            AppTextButton(ButtonLabel(stringResource(R.string.error_back)), onBack)
        }
    }
}
