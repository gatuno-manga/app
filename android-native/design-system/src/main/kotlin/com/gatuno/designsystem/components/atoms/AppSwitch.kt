package com.gatuno.designsystem.components.atoms

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The look of a switch. It takes no taps: the row around it is the target and says the state. */
@Composable
fun AppSwitch(
    checked: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = LocalGatunoColors.current
    val scheme = MaterialTheme.colorScheme
    Switch(
        checked = checked,
        onCheckedChange = null,
        modifier = modifier,
        colors =
            SwitchDefaults.colors(
                checkedThumbColor = scheme.onPrimary,
                checkedTrackColor = scheme.primary,
                uncheckedThumbColor = colors.textSecondary,
                uncheckedTrackColor = colors.hover,
                uncheckedBorderColor = colors.textSecondary,
            ),
    )
}
