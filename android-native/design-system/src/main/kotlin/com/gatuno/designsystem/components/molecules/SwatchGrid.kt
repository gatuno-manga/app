package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import kotlin.math.ceil

/** How many swatches a row has when the labels fit, the space between them and the most one takes. */
@Immutable
internal data class SwatchLayout(
    val columns: Int,
    val gap: Dp,
    val maxWidth: Dp = Dp.Infinity,
)

/** The [labels] of the swatches, in order, and the [style] they are drawn in. */
@Immutable
internal data class SwatchLabels(
    val labels: List<String>,
    val style: TextStyle,
)

/**
 * A choice of one of several swatches: a radio group named [name]. It has fewer columns than its
 * [layout] asks for when a word of a label would not fit in one, as with a large font. [swatch]
 * draws the one at a place.
 */
@Composable
internal fun SwatchGrid(
    name: String,
    texts: SwatchLabels,
    layout: SwatchLayout,
    modifier: Modifier = Modifier,
    swatch: @Composable (place: Int, modifier: Modifier) -> Unit,
) {
    val word = widestWord(texts)
    BoxWithConstraints(modifier.fillMaxWidth().selectableGroup().semantics { contentDescription = name }) {
        val fits = layout.widthIn(maxWidth) >= word
        val shown = if (fits) layout else layout.fewer(maxWidth, word)
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg)) {
            texts.labels.indices.chunked(shown.columns).forEach { places ->
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                    places.forEach { swatch(it, Modifier.width(shown.widthIn(this@BoxWithConstraints.maxWidth))) }
                }
            }
        }
    }
}

/** How wide a swatch is in a grid as wide as [room]. */
private fun SwatchLayout.widthIn(room: Dp): Dp = minOf((room - gap * (columns - 1)) / columns, maxWidth)

/** The rows of two, or one swatch a row when not even that leaves room for [word]. */
private fun SwatchLayout.fewer(
    room: Dp,
    word: Dp,
): SwatchLayout {
    val pairs = SwatchLayout(columns = 2, gap = GatunoSpacing.md)
    return if (pairs.widthIn(room) >= word) pairs else SwatchLayout(columns = 1, gap = 0.dp)
}

@Composable
private fun widestWord(texts: SwatchLabels): Dp {
    val measurer = rememberTextMeasurer()
    val widest =
        texts.labels.maxOf {
            measurer
                .measure(it, texts.style)
                .multiParagraph.intrinsics.minIntrinsicWidth
        }
    return with(LocalDensity.current) { ceil(widest).toDp() }
}
