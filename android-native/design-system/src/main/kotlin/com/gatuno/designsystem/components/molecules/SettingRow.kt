package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppSwitch
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val TileSize = 40.dp
private val TileIconSize = 20.dp

/** What the widest control may take beside the texts. */
private val ControlMaxWidth = 188.dp

/** From this font scale on the control goes under the texts, which need the whole width. */
private const val STACKED_FROM = 1.2f

/** Whether the title of a [SettingRow] changes while the person acts on the row. */
enum class RowTitle {
    Fixed,

    /** The title holds the value the control changes, so a screen reader says each new one. */
    Live,
}

/**
 * `Core/Molecule/Leitor/Item de ajuste`: a setting with its [tile], its title over what it is about,
 * and the [control] that changes it. With a large font the control sits under the texts.
 */
@Suppress("ContentSlotReused") // the font scale changes with the Activity, so no state of the control is lost
@Composable
fun SettingRow(
    text: ListItemText,
    tile: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    title: RowTitle = RowTitle.Fixed,
    control: @Composable () -> Unit,
) {
    val stacked = LocalDensity.current.fontScale >= STACKED_FROM
    Column(modifier.fillMaxWidth().padding(vertical = GatunoSpacing.md)) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tile()
            Texts(text, title, Modifier.weight(1f))
            if (!stacked) Box(Modifier.widthIn(max = ControlMaxWidth)) { control() }
        }
        if (stacked) Box(Modifier.align(Alignment.End).padding(top = GatunoSpacing.sm)) { control() }
    }
}

@Composable
private fun Texts(
    text: ListItemText,
    title: RowTitle,
    modifier: Modifier = Modifier,
) {
    val said = if (title == RowTitle.Live) Modifier.semantics { liveRegion = LiveRegionMode.Polite } else Modifier
    // Read whole before the control, which sits between the two texts by its height.
    Column(modifier.semantics { isTraversalGroup = true }, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(text.title, said, style = MaterialTheme.typography.labelLarge)
        Text(
            text = text.description,
            color = LocalGatunoColors.current.textSecondary,
            style = MaterialTheme.typography.labelSmall,
        )
    }
}

/** The icon of a [SettingRow], on its tile. It is decoration. */
@Composable
fun SettingTile(
    icon: ImageVector,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier.size(TileSize).background(LocalGatunoColors.current.hover, RoundedCornerShape(GatunoRadius.md)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(icon, contentDescription = null, Modifier.size(TileIconSize))
    }
}

/**
 * `Core/Molecule/Interruptor/Item`: a setting that is on or off. The whole row is one switch, read as
 * its texts and its state. It shows [checked] and nothing else, so it moves when the caller says so.
 */
@Composable
fun AppSwitchRow(
    text: ListItemText,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    tile: @Composable () -> Unit,
) {
    SettingRow(
        text = text,
        tile = tile,
        modifier = modifier.toggleable(checked, role = Role.Switch, onValueChange = onChange),
    ) {
        AppSwitch(checked)
    }
}
