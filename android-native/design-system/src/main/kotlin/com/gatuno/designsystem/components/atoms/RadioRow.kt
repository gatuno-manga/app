package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val RowHeight = 56.dp

/** A choice of a sheet as a whole row (`App/Molecule/Rádio/Item`). */
@Composable
fun RadioRow(
    text: String,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = RowHeight)
                .selectable(chosen, role = Role.RadioButton, onClick = onChoose)
                .padding(horizontal = GatunoSpacing.x2l, vertical = GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
    ) {
        val scheme = MaterialTheme.colorScheme
        val colors = RadioButtonDefaults.colors(scheme.primary, LocalGatunoColors.current.textSecondary)
        RadioButton(selected = chosen, onClick = null, colors = colors)
        Text(text, style = MaterialTheme.typography.bodyLarge, color = scheme.onSurface)
    }
}
