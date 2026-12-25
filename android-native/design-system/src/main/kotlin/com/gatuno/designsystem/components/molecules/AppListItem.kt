package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ArrowRightIcon
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The height at font scale 1.0; the row grows with its text. */
private val ItemMinHeight = 68.dp
private val ItemIconSize = 20.dp

/** What a row of a list says. */
@Immutable
class ListItemText(
    val title: String,
    val description: String,
)

/**
 * `App/Molecule/Lista/Item`: a row of the settings, with an icon, a title, what it is about and an
 * arrow. The whole row is one button, read as its title and its description.
 */
@Composable
fun AppListItem(
    icon: ImageVector,
    text: ListItemText,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.fillMaxWidth()) {
        Row(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .clickable(role = Role.Button, onClick = onClick)
                    .heightIn(min = ItemMinHeight)
                    .padding(vertical = GatunoSpacing.sm),
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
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
    Column(modifier) {
        Text(text.title, style = MaterialTheme.typography.labelLarge)
        Text(
            text = text.description,
            style = MaterialTheme.typography.bodySmall,
            color = LocalGatunoColors.current.textSecondary,
        )
    }
}
