package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ArrowRightIcon
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The height at font scale 1.0; the row grows with its text. */
private val ItemMinHeight = 68.dp
private val ItemIconSize = 20.dp

/** The space over and under the texts, and between them and the icons. */
private val ItemPadding = 14.dp

/** Whether a row chooses what a pane beside its list shows, and whether that is what the pane shows now. */
enum class RowSelection {
    /** The row opens something over the list: it is a button. */
    None,
    NotSelected,
    Selected,
}

/**
 * Makes the whole row one target. A row of a list with a pane beside it says whether it is the
 * selected one, by its fill and to a screen reader.
 */
@Composable
fun Modifier.listRow(
    selection: RowSelection,
    onClick: () -> Unit,
): Modifier {
    if (selection == RowSelection.None) return clickable(role = Role.Button, onClick = onClick)
    val selected = selection == RowSelection.Selected
    val fill = if (selected) Modifier.background(LocalGatunoColors.current.primary15) else Modifier
    return clip(RoundedCornerShape(GatunoRadius.md))
        .then(fill)
        .selectable(selected = selected, role = Role.Tab, onClick = onClick)
}

/** What a row of a list says. */
@Immutable
class ListItemText(
    val title: String,
    val description: String,
)

/**
 * `App/Molecule/Lista/Item`: a row of the settings, with an icon, a title, what it is about and an
 * arrow. The whole row is one target, read as its title and its description; [selection] says which.
 */
@Composable
fun AppListItem(
    icon: ImageVector,
    text: ListItemText,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    selection: RowSelection = RowSelection.None,
) {
    Column(modifier.fillMaxWidth()) {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .listRow(selection, onClick)
                    .heightIn(min = ItemMinHeight)
                    .padding(vertical = ItemPadding),
            horizontalArrangement = Arrangement.spacedBy(ItemPadding),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(icon, contentDescription = null, Modifier.size(ItemIconSize))
            Lines(text, Modifier.weight(1f))
            Icon(ArrowRightIcon, contentDescription = null, Modifier.size(ItemIconSize))
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    }
}

@Composable
private fun Lines(
    text: ListItemText,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(text.title, style = MaterialTheme.typography.labelLarge)
        Text(
            text = text.description,
            style = MaterialTheme.typography.bodySmall,
            color = LocalGatunoColors.current.textSecondary,
        )
    }
}
