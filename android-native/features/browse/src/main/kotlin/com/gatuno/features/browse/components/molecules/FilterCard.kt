package com.gatuno.features.browse.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private val BorderWidth = 1.dp

/** One item of a [filterCard]. */
internal class CardRow(
    val key: String,
    /** The space under it, unless it is the last. */
    val gap: Dp = GatunoSpacing.sm,
    val content: @Composable () -> Unit,
)

/**
 * A bordered card whose [rows] are items of the lazy list, so that a card with thousands of options
 * is drawn a screenful at a time.
 */
internal fun LazyListScope.filterCard(rows: List<CardRow>) {
    itemsIndexed(rows, key = { _, row -> row.key }) { index, row ->
        val slice = CardSlice(isFirst = index == 0, isLast = index == rows.lastIndex)
        val below = if (slice.isLast) GatunoSpacing.md else 0.dp
        Box(Modifier.fillMaxWidth().padding(bottom = below).cardSlice(slice, MaterialTheme.colorScheme.outline)) {
            Box(Modifier.padding(horizontal = GatunoSpacing.lg).padding(slice.inside(row.gap))) { row.content() }
        }
    }
}

private data class CardSlice(
    val isFirst: Boolean,
    val isLast: Boolean,
) {
    fun inside(gap: Dp) =
        PaddingValues(
            top = if (isFirst) GatunoSpacing.lg else 0.dp,
            bottom = if (isLast) GatunoSpacing.lg else gap,
        )
}

/** Draws the part of the card's border that falls on this slice; the rest is past its edges. */
private fun Modifier.cardSlice(
    slice: CardSlice,
    color: Color,
): Modifier =
    clipToBounds().drawBehind {
        val radius = GatunoRadius.xl.toPx()
        val width = BorderWidth.toPx()
        val top = if (slice.isFirst) width / 2 else -radius * 2
        val bottom = if (slice.isLast) size.height - width / 2 else size.height + radius * 2
        drawRoundRect(
            color = color,
            topLeft = Offset(width / 2, top),
            size = Size(size.width - width, bottom - top),
            cornerRadius = CornerRadius(radius),
            style = Stroke(width),
        )
    }
