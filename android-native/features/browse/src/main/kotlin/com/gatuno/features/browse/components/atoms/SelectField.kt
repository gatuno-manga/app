package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.components.BrowseIcons

private val MinHeight = 48.dp
private val ChevronSize = 20.dp

/** The choices of a [SelectField]: the [texts], which one is [selected], and the accessible [label]. */
@Immutable
internal data class SelectOptions(
    val label: String,
    val texts: List<String>,
    val selected: Int,
)

/** A closed list of choices: a tap opens a menu over it. */
@Composable
internal fun SelectField(
    options: SelectOptions,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    Box(modifier) {
        SelectedValue(options, onOpen = { open = true })
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
        ) {
            options.texts.forEachIndexed { index, text ->
                DropdownMenuItem(
                    text = { Text(text, style = MaterialTheme.typography.bodyMedium) },
                    onClick = {
                        open = false
                        onSelect(index)
                    },
                    modifier = Modifier.semantics { selected = index == options.selected },
                    colors = MenuDefaults.itemColors(textColor = MaterialTheme.colorScheme.onSurface),
                )
            }
        }
    }
}

/** A screen reader says the label, then the choice as the state of the field. */
@Composable
private fun SelectedValue(
    options: SelectOptions,
    onOpen: () -> Unit,
) {
    val value = options.texts[options.selected]
    val spoken =
        Modifier.clickable(role = Role.DropdownList, onClick = onOpen).clearAndSetSemantics {
            contentDescription = options.label
            stateDescription = value
        }
    Row(
        modifier = Modifier.fieldSurface().then(spoken).padding(GatunoSpacing.md, GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Text(
            text = value,
            modifier = Modifier.weight(1f),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Icon(BrowseIcons.ChevronDown, null, Modifier.size(ChevronSize), LocalGatunoColors.current.textSecondary)
    }
}

@Composable
private fun Modifier.fieldSurface(): Modifier {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val scheme = MaterialTheme.colorScheme
    return fillMaxWidth()
        .heightIn(min = MinHeight)
        .clip(shape)
        .background(scheme.surfaceContainerHighest)
        .border(1.dp, scheme.outline, shape)
}
