package com.gatuno.designsystem.components

import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.foundation.text.modifiers.TextAutoSizeLayoutScope
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp

/**
 * For a text in [style] whose room is fixed: one that does not fit at a large font scale, or that
 * would have a word broken over two lines, is drawn smaller, never below its size at font scale 1.0.
 */
@Composable
fun autoSizeDownToUnscaled(style: TextStyle): TextAutoSize {
    // The size at font scale 1.0. Below that scale it is more than the size of the style, which then stays.
    val unscaled =
        with(LocalDensity.current) {
            style.fontSize.value.dp
                .toSp()
        }
    val smallest = if (unscaled < style.fontSize) unscaled else style.fontSize
    return WholeWordsAutoSize(smallest, style.fontSize)
}

/** The steps of Compose stop at a text that fits its lines, also when it does so with a broken word. */
private data class WholeWordsAutoSize(
    private val smallest: TextUnit,
    private val largest: TextUnit,
) : TextAutoSize {
    private val steps = TextAutoSize.StepBased(minFontSize = smallest, maxFontSize = largest)

    override fun TextAutoSizeLayoutScope.getFontSize(
        constraints: Constraints,
        text: AnnotatedString,
    ): TextUnit {
        // Before the steps, which stop up to one step under the largest size.
        val whole = isWhole(performLayout(constraints, text, largest), constraints)
        return if (whole) largest else smaller(constraints, text)
    }

    private fun TextAutoSizeLayoutScope.smaller(
        constraints: Constraints,
        text: AnnotatedString,
    ): TextUnit {
        val fitting = with(steps) { getFontSize(constraints, text) }
        val longestWord = performLayout(constraints, text, fitting).multiParagraph.intrinsics.minIntrinsicWidth
        if (longestWord <= constraints.maxWidth) return fitting
        val whole = (fitting.toPx() * constraints.maxWidth / longestWord).toSp()
        return if (whole > smallest) whole else smallest
    }

    // Not hasVisualOverflow: a text whose size is rounded down to a pixel has it too.
    private fun isWhole(
        layout: TextLayoutResult,
        constraints: Constraints,
    ): Boolean {
        val drawn = layout.multiParagraph
        val lines = !drawn.didExceedMaxLines && !layout.isLineEllipsized(layout.lineCount - 1)
        val words = drawn.intrinsics.minIntrinsicWidth <= constraints.maxWidth
        return lines && words && drawn.height <= constraints.maxHeight
    }
}
