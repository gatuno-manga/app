package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * A full-screen error with a retry action and, when [onBack] is given, a back action. Without
 * [onBack] no back button is drawn, for screens that already have a back bar.
 */
@Composable
fun ErrorView(
    message: String,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
    onBack: (() -> Unit)? = null,
) {
    CenteredMessage(modifier) {
        Text(
            text = message,
            modifier = Modifier.fillMaxWidth(),
            style = MaterialTheme.typography.bodyMedium,
            textAlign = TextAlign.Center,
        )
        Spacer(Modifier.height(GatunoSpacing.lg))
        AppButton(ButtonLabel(stringResource(R.string.error_retry)), onRetry)
        if (onBack != null) {
            Spacer(Modifier.height(GatunoSpacing.lg))
            AppTextButton(ButtonLabel(stringResource(R.string.error_back)), onBack)
        }
    }
}
