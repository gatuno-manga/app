package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

/**
 * The filled primary button: the main action of a screen. In [ButtonState.Loading] it keeps its
 * width, shows the indicator and does not call [onClick].
 */
@Composable
fun AppButton(
    label: ButtonLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    state: ButtonState = ButtonState.Enabled,
) {
    FilledOverlay {
        Button(
            onClick = onClick,
            modifier = modifier.defaultMinSize(minHeight = ButtonMinHeight).loadingSemantics(state),
            enabled = state == ButtonState.Enabled,
            shape = RoundedCornerShape(GatunoRadius.md),
            colors = filledColors(state),
            contentPadding = PaddingValues(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.lg),
        ) {
            ButtonContent(label, state)
        }
    }
}

@Composable
private fun filledColors(state: ButtonState): ButtonColors {
    val scheme = MaterialTheme.colorScheme
    val loading = state == ButtonState.Loading
    return ButtonDefaults.buttonColors(
        containerColor = scheme.primary,
        contentColor = scheme.onPrimary,
        // The indicator of a loading button needs the whole fill: a fainter one is too close to it.
        disabledContainerColor =
            if (loading) scheme.primary else scheme.onSurface.copy(alpha = DISABLED_CONTAINER_ALPHA),
        disabledContentColor = if (loading) scheme.onPrimary else scheme.onSurface.copy(alpha = DISABLED_ALPHA),
    )
}
