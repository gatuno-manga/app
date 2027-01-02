package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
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
import com.gatuno.designsystem.theme.LocalGatunoColors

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
) = ErrorView(FailureText(message), onRetry, modifier, retry, onBack)

/** The [ErrorView] that also says why: both texts of [text] are announced when they appear. */
@Composable
fun ErrorView(
    text: FailureText,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    retry: ButtonState = ButtonState.Enabled,
    onBack: (() -> Unit)? = null,
) {
    CenteredMessage(modifier) {
        Sentences(text)
        Spacer(Modifier.height(GatunoSpacing.lg))
        AppButton(ButtonLabel(stringResource(R.string.error_retry)), onRetry, state = retry)
        if (onBack != null) {
            Spacer(Modifier.height(GatunoSpacing.lg))
            AppTextButton(ButtonLabel(stringResource(R.string.error_back)), onBack)
        }
    }
}

@Composable
private fun Sentences(text: FailureText) {
    // On each text itself: a live region is announced only by the node that holds the text.
    val announced = Modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite }
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Text(
            text = text.message,
            modifier = announced,
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        if (text.detail != null) {
            Text(
                text = text.detail,
                modifier = announced,
                style = MaterialTheme.typography.bodySmall,
                color = LocalGatunoColors.current.textMuted,
                textAlign = TextAlign.Center,
            )
        }
    }
}
