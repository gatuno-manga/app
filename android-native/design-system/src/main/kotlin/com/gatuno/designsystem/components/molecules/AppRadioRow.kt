package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppRadio
import com.gatuno.designsystem.theme.GatunoSpacing

private val RowMinHeight = 56.dp

/** The room of the radio, whose ring is smaller. */
private val RadioSize = 40.dp

/**
 * `App/Molecule/Rádio/Item`: one choice of a list where one is chosen. The whole row is the radio
 * button, read as its [label]. The list around it is the group (`selectableGroup`).
 */
@Composable
fun AppRadioRow(
    label: String,
    selected: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = RowMinHeight)
                .selectable(selected, role = Role.RadioButton, onClick = onChoose),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(RadioSize), contentAlignment = Alignment.Center) { AppRadio(selected) }
        Text(label, Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)
    }
}
