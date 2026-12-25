package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/**
 * An outlined button, 48 dp high, for an action that sits next to a primary one. In
 * [ButtonState.Loading] it keeps its width, shows the indicator and does not call [onClick].
 */
@Composable
fun AppOutlinedButton(
    label: ButtonLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    tone: AppOutlinedButtonTone = AppOutlinedButtonTone.Neutral,
    state: ButtonState = ButtonState.Enabled,
) {
    val color = tone.color()
    OutlinedButton(
        onClick = onClick,
        modifier = modifier.defaultMinSize(minHeight = ButtonMinHeight).loadingSemantics(state),
        enabled = state == ButtonState.Enabled,
        shape = RoundedCornerShape(GatunoRadius.md),
        colors = outlinedColors(color, state),
        border = outlineBorder(tone, state),
        contentPadding = PaddingValues(horizontal = GatunoSpacing.x2l),
    ) {
        ButtonContent(label, state)
    }
}

@Composable
private fun outlinedColors(
    color: Color,
    state: ButtonState,
): ButtonColors =
    ButtonDefaults.outlinedButtonColors(
        contentColor = color,
        disabledContentColor = if (state == ButtonState.Loading) color else color.copy(alpha = DISABLED_ALPHA),
    )

@Composable
private fun outlineBorder(
    tone: AppOutlinedButtonTone,
    state: ButtonState,
): BorderStroke {
    val outline =
        when (tone) {
            AppOutlinedButtonTone.Neutral -> MaterialTheme.colorScheme.outline
            AppOutlinedButtonTone.Danger -> LocalGatunoColors.current.danger40
        }
    return BorderStroke(
        1.dp,
        if (state ==
            ButtonState.Disabled
        ) {
            outline.copy(alpha = outline.alpha * DISABLED_ALPHA)
        } else {
            outline
        },
    )
}

@Composable
private fun AppOutlinedButtonTone.color(): Color =
    when (this) {
        AppOutlinedButtonTone.Neutral -> MaterialTheme.colorScheme.onSurface
        AppOutlinedButtonTone.Danger -> MaterialTheme.colorScheme.error
    }
