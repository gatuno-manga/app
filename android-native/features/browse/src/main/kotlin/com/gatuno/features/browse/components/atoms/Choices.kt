package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.components.BrowseIcons

private val RowHeight = 56.dp
private val Target = 48.dp
private val Tile = 40.dp
private val IconSize = 20.dp
private val CheckSize = 16.dp

/** A choice of a sheet as a whole row (`App/Molecule/Rádio/Item`). */
@Composable
internal fun RadioRow(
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

/** A choice of a segmented control that is an icon, named [label]. */
@Composable
internal fun IconSegment(
    icon: ImageVector,
    label: String,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val scheme = MaterialTheme.colorScheme
    Box(
        modifier =
            modifier
                .size(Target)
                .selectable(chosen, role = Role.RadioButton, onClick = onChoose)
                .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) {
        val shape = RoundedCornerShape(GatunoRadius.md)
        Box(
            modifier =
                Modifier
                    .size(
                        Tile,
                    ).clip(shape)
                    .then(if (chosen) Modifier.background(scheme.primary) else Modifier),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, null, Modifier.size(IconSize), if (chosen) scheme.onPrimary else scheme.onSurface)
        }
    }
}

/** A choice of a segmented control that is a short text; the chosen one has a check too. */
@Composable
internal fun TextSegment(
    text: String,
    chosen: Boolean,
    onChoose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .heightIn(min = Target)
                .selectable(chosen, role = Role.RadioButton, onClick = onChoose)
                .then(if (chosen) Modifier.background(LocalGatunoColors.current.primary40) else Modifier),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm, Alignment.CenterHorizontally),
    ) {
        val ink = MaterialTheme.colorScheme.onSurface
        if (chosen) Icon(BrowseIcons.Check, null, Modifier.size(CheckSize), ink)
        Text(text, style = MaterialTheme.typography.labelLarge, color = ink)
    }
}
