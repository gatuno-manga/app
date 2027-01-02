package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.LocalGatunoColors

private val IconSize = 24.dp
private val TargetSize = 48.dp
private val TileSize = 32.dp
private val TileIconSize = 20.dp

/**
 * An icon-only button inside a 48 dp touch target. [contentDescription] is required: it is the
 * accessible name and the tooltip. A null [onClick] disables it.
 */
@Composable
fun AppIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    IconButtonTooltip(contentDescription, modifier) {
        IconButton(onClick = { onClick?.invoke() }, modifier = Modifier.size(TargetSize), enabled = onClick != null) {
            Icon(icon, contentDescription, Modifier.size(IconSize))
        }
    }
}

/** [AppIconButton] drawn on a filled `primary` container. */
@Composable
fun AppFilledIconButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    IconButtonTooltip(contentDescription, modifier) {
        FilledOverlay {
            FilledIconButton(
                onClick = { onClick?.invoke() },
                modifier = Modifier.size(TargetSize),
                enabled = onClick != null,
            ) {
                Icon(icon, contentDescription, Modifier.size(IconSize))
            }
        }
    }
}

/** [AppIconButton] drawn on a bordered 32 dp tile (`Core/Atom/Leitor/Botão ícone`), as a step button. */
@Composable
fun AppTileButton(
    icon: ImageVector,
    contentDescription: String,
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
) {
    val shape = RoundedCornerShape(GatunoRadius.md)
    IconButtonTooltip(contentDescription, modifier) {
        IconButton(onClick = { onClick?.invoke() }, modifier = Modifier.size(TargetSize), enabled = onClick != null) {
            Box(
                Modifier
                    .size(TileSize)
                    .alpha(if (onClick == null) DISABLED_ALPHA else 1f)
                    .background(LocalGatunoColors.current.hover, shape)
                    .border(1.dp, MaterialTheme.colorScheme.outline, shape),
                contentAlignment = Alignment.Center,
            ) {
                Icon(icon, contentDescription, Modifier.size(TileIconSize), MaterialTheme.colorScheme.onSurface)
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun IconButtonTooltip(
    description: String,
    modifier: Modifier = Modifier,
    button: @Composable () -> Unit,
) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(description) } },
        state = rememberTooltipState(),
        modifier = modifier,
        content = button,
    )
}
