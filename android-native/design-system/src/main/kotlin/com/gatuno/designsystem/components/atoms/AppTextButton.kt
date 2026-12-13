package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * A text-only button for dialog actions and other low-emphasis choices. In [ButtonState.Loading] it
 * keeps its width, shows the indicator and does not call [onClick].
 */
@Composable
fun AppTextButton(
    label: ButtonLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: AppTextButtonTone = AppTextButtonTone.Neutral,
    state: ButtonState = ButtonState.Enabled,
) {
    val color = tone.color()
    TextButton(
        onClick = onClick,
        modifier = modifier.defaultMinSize(minHeight = ButtonMinHeight).loadingSemantics(state),
        enabled = state == ButtonState.Enabled,
        colors =
            ButtonDefaults.textButtonColors(
                contentColor = color,
                disabledContentColor = if (state == ButtonState.Loading) color else color.copy(alpha = DISABLED_ALPHA),
            ),
        contentPadding = PaddingValues(horizontal = GatunoSpacing.md),
    ) {
        ButtonContent(label, state)
    }
}

@Composable
private fun AppTextButtonTone.color(): Color =
    when (this) {
        AppTextButtonTone.Neutral -> MaterialTheme.colorScheme.onSurface
        AppTextButtonTone.Primary -> MaterialTheme.colorScheme.primary
        AppTextButtonTone.Danger -> MaterialTheme.colorScheme.error
    }
