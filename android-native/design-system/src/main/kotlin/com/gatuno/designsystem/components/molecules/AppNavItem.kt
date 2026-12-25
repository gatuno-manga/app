package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The height of a bar and of a rail item (`HOME-A5`), well above the 48 dp touch target. */
val NavItemExtent = 80.dp

private val PillWidth = 64.dp
private val PillHeight = 32.dp
private val IconSize = 24.dp
private const val SELECTED_PILL_ALPHA = 0.15f

/** A tab the bar or the rail shows: its [label] and its [icon]. */
@Immutable
data class AppNavTab(
    val label: String,
    val icon: ImageVector,
)

/** The tabs a bar or a rail shows, and the index of the selected one. */
@Immutable
data class AppNavState(
    val tabs: List<AppNavTab>,
    val selectedIndex: Int,
)

/**
 * One tab of the bottom bar or the rail. It is a semantic button with the label, a selected state
 * and a tap action, and its visual children are excluded from semantics (`HOME-A4`). The selected
 * icon sits in a `primary` pill at 15%; one glyph serves both states. The design has 16 dp free
 * under the label: that room is not a padding, so the label can take it at a large font scale.
 * A label wider than its tab at a large font scale is drawn smaller, down to its size at font scale
 * 1.0, and only then ellipsised. [labelInset] is kept free on both sides of the label.
 */
@Composable
fun AppNavItem(
    tab: AppNavTab,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    labelInset: Dp = 0.dp,
) {
    Box(
        modifier = modifier.buttonSemantics(tab, if (selected) Selection.Selected else Selection.Unselected, onClick),
        contentAlignment = Alignment.Center,
    ) {
        Column(
            modifier =
                Modifier
                    .fillMaxSize()
                    .clickable(role = Role.Button, onClick = onClick)
                    .padding(top = 12.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            NavGlyph(tab.icon, selected)
            NavLabel(tab.label, selected, Modifier.padding(start = labelInset, top = 4.dp, end = labelInset))
        }
    }
}

private enum class Selection { Selected, Unselected }

/** The label, the selected state and the tap action, with the visual children left out. */
private fun Modifier.buttonSemantics(
    tab: AppNavTab,
    selection: Selection,
    onClick: () -> Unit,
): Modifier =
    clearAndSetSemantics {
        contentDescription = tab.label
        role = Role.Button
        selected = selection == Selection.Selected
        onClick(label = tab.label) {
            onClick()
            true
        }
    }

@Composable
private fun NavGlyph(
    icon: ImageVector,
    selected: Boolean,
) {
    val colors = MaterialTheme.colorScheme
    val pill = if (selected) colors.primary.copy(alpha = SELECTED_PILL_ALPHA) else colors.background
    Box(
        modifier = Modifier.size(PillWidth, PillHeight).background(pill, RoundedCornerShape(PillHeight / 2)),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            imageVector = icon,
            contentDescription = null,
            modifier = Modifier.size(IconSize),
            tint = if (selected) colors.primary else colors.onSurfaceVariant,
        )
    }
}

@Composable
private fun NavLabel(
    label: String,
    selected: Boolean,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val style = MaterialTheme.typography.labelSmall
    // The size at font scale 1.0. Below that scale it is more than the size of the style, which then stays.
    val unscaled =
        with(LocalDensity.current) {
            style.fontSize.value.dp
                .toSp()
        }
    val smallest = if (unscaled < style.fontSize) unscaled else style.fontSize
    Text(
        text = label,
        modifier = modifier,
        style = style,
        color = if (selected) colors.onBackground else colors.onSurfaceVariant,
        textAlign = TextAlign.Center,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        autoSize = TextAutoSize.StepBased(minFontSize = smallest, maxFontSize = style.fontSize),
    )
}
