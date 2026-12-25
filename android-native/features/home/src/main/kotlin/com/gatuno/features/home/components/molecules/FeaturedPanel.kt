package com.gatuno.features.home.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

private val PanelShape = RoundedCornerShape(24.dp)
private val PanelPadding = 32.dp

/** The panel sits a little above the middle, to leave room for the indicator. */
private val PanelLift = 10.dp

/** The panel of a slide: a [cover] and [texts], laid out by [style] on [fill]. */
@Composable
@Suppress("ContentSlotReused") // the style follows the window class, and neither slot has state to keep
internal fun FeaturedPanel(
    style: FeaturedPanelStyle,
    fill: Color,
    cover: @Composable () -> Unit,
    modifier: Modifier = Modifier,
    texts: @Composable (Modifier) -> Unit,
) {
    when (style) {
        FeaturedPanelStyle.Stacked ->
            Column(
                modifier.panel(fill).padding(GatunoSpacing.xl),
                verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                cover()
                texts(Modifier.widthIn(max = style.texts))
            }
        FeaturedPanelStyle.Beside ->
            Row(
                modifier.panel(fill).padding(PanelPadding),
                horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.x3l),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                cover()
                texts(Modifier.weight(1f, fill = false).widthIn(max = style.texts))
            }
    }
}

@Composable
private fun Modifier.panel(fill: Color): Modifier =
    padding(horizontal = GatunoSpacing.xl)
        .offset(y = -PanelLift)
        .background(fill, PanelShape)
        .border(1.dp, MaterialTheme.colorScheme.outline, PanelShape)
