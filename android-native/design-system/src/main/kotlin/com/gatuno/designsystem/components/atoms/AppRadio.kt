package com.gatuno.designsystem.components.atoms

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The look of a radio button. It takes no taps: the row around it is the target and says the state. */
@Composable
fun AppRadio(
    selected: Boolean,
    modifier: Modifier = Modifier,
) {
    RadioButton(
        selected = selected,
        onClick = null,
        modifier = modifier,
        colors =
            RadioButtonDefaults.colors(
                selectedColor = MaterialTheme.colorScheme.primary,
                unselectedColor = LocalGatunoColors.current.textSecondary,
            ),
    )
}
