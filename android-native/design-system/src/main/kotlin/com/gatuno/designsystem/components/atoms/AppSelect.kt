package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.CheckIcon
import com.gatuno.designsystem.components.ChevronDownIcon
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val TargetHeight = 48.dp
private val BoxHeight = 36.dp
private val ChevronSize = 16.dp
private val CheckSize = 18.dp

/** The choices of an [AppSelect], in order, and the place of the current one. */
@Immutable
data class SelectOptions(
    val labels: List<String>,
    val current: Int,
)

/**
 * A closed choice (the selector of `Core/Molecule/Leitor/Item de ajuste`): it shows the current
 * option and opens a menu of all of them. A screen reader finds one drop-down named [label] whose
 * state is the current option. [onSelect] gets the place of the option, also of the current one.
 */
@Composable
fun AppSelect(
    label: String,
    options: SelectOptions,
    onSelect: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    var open by remember { mutableStateOf(false) }
    val current = options.labels[options.current]
    Box(modifier) {
        Box(
            Modifier
                .heightIn(min = TargetHeight)
                .clickable(role = Role.DropdownList) { open = true }
                .semantics {
                    contentDescription = label
                    stateDescription = current
                },
            contentAlignment = Alignment.Center,
        ) {
            Closed(current)
        }
        Menu(options, open, { open = false }, onSelect)
    }
}

@Composable
private fun Menu(
    options: SelectOptions,
    open: Boolean,
    onClose: () -> Unit,
    onSelect: (Int) -> Unit,
) {
    DropdownMenu(
        expanded = open,
        onDismissRequest = onClose,
        modifier = Modifier.selectableGroup(),
        containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
    ) {
        options.labels.forEachIndexed { place, option ->
            Option(option, chosen = place == options.current) {
                onClose()
                onSelect(place)
            }
        }
    }
}

@Composable
private fun Closed(
    current: String,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    Row(
        modifier = modifier.clearAndSetSemantics {}.closedBox(),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = current,
            modifier = Modifier.weight(1f, fill = false),
            color = scheme.onSurface,
            style = MaterialTheme.typography.labelMedium,
        )
        Icon(ChevronDownIcon, null, Modifier.size(ChevronSize), LocalGatunoColors.current.textSecondary)
    }
}

@Composable
private fun Modifier.closedBox(): Modifier {
    val shape = RoundedCornerShape(GatunoRadius.md)
    val scheme = MaterialTheme.colorScheme
    return clip(shape)
        .background(scheme.surfaceContainerHighest)
        .border(1.dp, scheme.outline, shape)
        .heightIn(min = BoxHeight)
        .padding(vertical = GatunoSpacing.xs)
        .padding(start = GatunoSpacing.md, end = GatunoSpacing.sm)
}

@Composable
private fun Option(
    text: String,
    chosen: Boolean,
    onChoose: () -> Unit,
) {
    val ink = MaterialTheme.colorScheme.onSurface
    DropdownMenuItem(
        text = { Text(text, color = ink, style = MaterialTheme.typography.labelLarge) },
        onClick = onChoose,
        modifier =
            Modifier.semantics {
                role = Role.RadioButton
                selected = chosen
            },
        trailingIcon = { if (chosen) Icon(CheckIcon, null, Modifier.size(CheckSize), ink) },
    )
}
