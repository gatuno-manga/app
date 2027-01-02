package com.gatuno.features.library.components.atoms

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.LocalGatunoColors

private val ThinBar = 4.dp
private val ThickBar = 12.dp
private val Gap = 1.dp
private val DotSize = 8.dp

/** A bar with the part [done] filled, from 0 to 1, in [color]. */
@Composable
internal fun ProgressBar(
    done: Float,
    color: Color,
    modifier: Modifier = Modifier,
) {
    val track = LocalGatunoColors.current.text10
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(
        modifier
            .fillMaxWidth()
            .height(ThinBar)
            .semantics { progressBarRangeInfo = ProgressBarRangeInfo(done, 0f..1f) },
    ) {
        val round = CornerRadius(size.height / 2)
        val filled = Size(size.width * done, size.height)
        drawRoundRect(track, cornerRadius = round)
        drawRoundRect(color, Offset(if (mirrored) size.width - filled.width else 0f, 0f), filled, round)
    }
}

/** A part of a [SpaceBar]: its [share] of the whole bar, from 0 to 1, and its [name] in the words beside it. */
@Immutable
internal data class SpacePart(
    val name: String,
    val share: Float,
    val color: Color,
)

/** The parts of a [SpaceBar], in order. */
@Immutable
internal data class SpaceParts(
    val all: List<SpacePart>,
)

/** The space of the device: the [parts] in use, one after the other, over what is free. The words beside it say it. */
@Composable
internal fun SpaceBar(
    parts: SpaceParts,
    modifier: Modifier = Modifier,
) {
    val track = LocalGatunoColors.current.text10
    val mirrored = LocalLayoutDirection.current == LayoutDirection.Rtl
    Canvas(
        modifier
            .fillMaxWidth()
            .height(ThickBar)
            .clip(CircleShape)
            .background(track),
    ) {
        var start = 0f
        parts.all.forEach { part ->
            val width = size.width * part.share
            val left = if (mirrored) size.width - start - width else start
            drawRect(part.color, Offset(left, 0f), Size((width - Gap.toPx()).coerceAtLeast(Gap.toPx()), size.height))
            start += width
        }
    }
}

/** The mark of a part of the bar beside its name. */
@Composable
internal fun PartDot(
    color: Color,
    modifier: Modifier = Modifier,
) {
    Box(modifier.size(DotSize).background(color, CircleShape))
}

/** The colours of the parts, the largest first and the rest last. */
@Composable
internal fun partColors(): List<Color> {
    val scheme = MaterialTheme.colorScheme
    return listOf(
        scheme.primary,
        scheme.primary.copy(alpha = SECOND),
        scheme.onSurface.copy(alpha = THIRD),
        scheme.onSurface.copy(alpha = REST),
    )
}

private const val SECOND = 0.75f
private const val THIRD = 0.85f
private const val REST = 0.55f
