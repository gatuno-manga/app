package com.gatuno.features.authentication.components.atoms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.selection.triStateToggleable
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

private val RowMinHeight = 48.dp

/** A checkbox with its label (`App/Atom/Caixa de seleção`): the whole row is the target, and one node. */
@Composable
internal fun AppCheckboxRow(
    label: String,
    state: ToggleableState,
    onToggle: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = RowMinHeight)
                .triStateToggleable(state, role = Role.Checkbox, onClick = onToggle)
                .padding(horizontal = GatunoSpacing.md),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = state == ToggleableState.On, onCheckedChange = null)
        Text(label, style = MaterialTheme.typography.bodyMedium)
    }
}
