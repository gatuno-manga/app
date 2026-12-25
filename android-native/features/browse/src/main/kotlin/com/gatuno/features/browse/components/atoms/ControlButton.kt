package com.gatuno.features.browse.components.atoms

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private val Target = 48.dp
private val Tile = 44.dp
private val IconSize = 20.dp
private val BadgeSide = 18.dp
private val BadgeOffset = 2.dp
private const val QUIET_ALPHA = 0.5f

/**
 * A button of the control row (`Core/Atom/Leitor/Botão ícone`): a 44 dp tile in a 48 dp target. With
 * a [count] above 0 it takes the primary look and shows it in a badge. [label] is the accessible
 * name and the tooltip, and says the count itself.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun ControlButton(
    icon: ImageVector,
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    count: Int = 0,
) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(label) } },
        state = rememberTooltipState(),
    ) {
        Box(
            modifier =
                modifier
                    .size(Target)
                    .clip(RoundedCornerShape(GatunoRadius.md))
                    .clickable(role = Role.Button, onClick = onClick)
                    .semantics { contentDescription = label },
            contentAlignment = Alignment.Center,
        ) {
            Box(Modifier.size(Tile).tile(count > 0), contentAlignment = Alignment.Center) {
                val scheme = MaterialTheme.colorScheme
                Icon(icon, null, Modifier.size(IconSize), if (count > 0) scheme.onPrimary else scheme.onSurface)
                if (count > 0) CountBadge(count, Modifier.align(Alignment.TopEnd))
            }
        }
    }
}

@Composable
private fun Modifier.tile(filled: Boolean): Modifier {
    val scheme = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(GatunoRadius.md)
    return if (filled) {
        background(scheme.primary, shape)
    } else {
        background(scheme.surfaceContainerHighest.copy(alpha = QUIET_ALPHA), shape).border(1.dp, scheme.outline, shape)
    }
}

@Composable
private fun CountBadge(
    count: Int,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier =
            modifier
                .clearAndSetSemantics {}
                .offset(x = BadgeOffset, y = -BadgeOffset)
                .defaultMinSize(BadgeSide, BadgeSide)
                .background(MaterialTheme.colorScheme.onSurface, CircleShape)
                .padding(horizontal = GatunoSpacing.xs),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = count.toString(),
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.background,
            maxLines = 1,
        )
    }
}
