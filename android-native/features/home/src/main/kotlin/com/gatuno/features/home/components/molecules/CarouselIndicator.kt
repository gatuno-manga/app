package com.gatuno.features.home.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.home.R

private val DotHeight = 8.dp
private val CurrentDotWidth = 24.dp

/**
 * One dot per slide, the [current] one wide (`HOME-C5`). For a screen reader it is one label, "Slide
 * 2 of 5", and not a set of buttons (`HOME-G5`). A single slide has no indicator.
 */
@Composable
internal fun CarouselIndicator(
    current: Int,
    count: Int,
    modifier: Modifier = Modifier,
) {
    if (count < 2) return
    val label = stringResource(R.string.home_home_indicator, current + 1, count)
    Row(
        modifier = modifier.clearAndSetSemantics { contentDescription = label },
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        repeat(count) { index ->
            val shown = index == current
            val color = if (shown) MaterialTheme.colorScheme.primary else LocalGatunoColors.current.textMuted
            Box(
                Modifier
                    .size(if (shown) CurrentDotWidth else DotHeight, DotHeight)
                    .background(color, RoundedCornerShape(GatunoRadius.pill)),
            )
        }
    }
}
