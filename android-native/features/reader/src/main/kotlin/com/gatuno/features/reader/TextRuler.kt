package com.gatuno.features.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import kotlin.math.roundToInt

/** Figma `Leitor/Régua de leitura`: how much of the page outside the band is covered. */
private const val VEIL = 0.72f
private val BandBar = 3.dp

/** The test tag of the band of the ruler. */
internal const val RULER_TAG = "reading-ruler"

/** Where the band starts: in the middle. */
private const val CENTRED = 0.5f

/**
 * The reading ruler (`READ-C20`, `READ-A4`): the page is dimmed except for a band of one line, which
 * the user drags, or moves a line at a time with a screen reader. It lets the touches outside the
 * band through to the text. [line] is the height of a line in [look].
 */
@Composable
internal fun TextRuler(
    look: TextLook,
    modifier: Modifier = Modifier,
) {
    val density = LocalDensity.current
    BoxWithConstraints(modifier.fillMaxSize()) {
        val page = constraints.maxHeight.toFloat()
        val line = with(density) { look.body.fontSize.toPx() } * look.line
        val room = (page - line).coerceAtLeast(0f)
        // A share of the room, not pixels: after a turn of the screen the band is on it still.
        var share by rememberSaveable { mutableFloatStateOf(CENTRED) }
        val top = share * room
        // From the place as it is now, not as it was drawn: two moves before a frame both count.
        val moveBy = { by: Float -> if (room > 0) share = (share + by / room).coerceIn(0f, 1f) }
        val topDp = with(density) { top.toDp() }
        val lineDp = with(density) { line.toDp() }
        Veil(look, topDp, lineDp)
        val range = ProgressBarRangeInfo(if (line > 0) top / line else 0f, 0f..if (line > 0) room / line else 0f)
        val band = Modifier.fillMaxWidth().height(lineDp).offset { IntOffset(0, top.roundToInt()) }
        Band(look, range, { lines -> moveBy(lines * line) }, band)
    }
}

/** What covers the page above and under the band, which starts at [top] and is [line] tall. */
@Composable
private fun BoxWithConstraintsScope.Veil(
    look: TextLook,
    top: Dp,
    line: Dp,
) {
    val veil = look.palette.background.copy(alpha = VEIL)
    Box(Modifier.fillMaxWidth().height(top).background(veil))
    Box(
        Modifier
            .fillMaxWidth()
            .height((maxHeight - top - line).coerceAtLeast(0.dp))
            .offset(y = top + line)
            .background(veil),
    )
}

/** The band. [range] is where it is, in lines, and [move] moves it by lines. */
@Composable
private fun Band(
    look: TextLook,
    range: ProgressBarRangeInfo,
    move: (Float) -> Unit,
    modifier: Modifier = Modifier,
) {
    val moveBy by rememberUpdatedState(move)
    val height = with(LocalDensity.current) { look.body.fontSize.toPx() } * look.line
    Box(
        modifier
            .testTag(RULER_TAG)
            .clip(RoundedCornerShape(4.dp))
            .background(look.palette.highlight)
            .drawBehind { drawRect(look.accent, size = Size(BandBar.toPx(), size.height)) }
            .pointerInput(height) {
                detectVerticalDragGestures { change, amount ->
                    change.consume()
                    moveBy(amount / height)
                }
            }.adjustable(range) { moveBy(it) },
    )
}

/** What a screen reader reads of the band, and the ways it moves it a line at a time (`READ-A4`). */
@Composable
private fun Modifier.adjustable(
    range: ProgressBarRangeInfo,
    move: (Float) -> Unit,
): Modifier {
    val label = stringResource(R.string.reader_reading_ruler_semantics)
    val up = stringResource(R.string.reader_reading_ruler_up)
    val down = stringResource(R.string.reader_reading_ruler_down)
    return semantics {
        contentDescription = label
        progressBarRangeInfo = range
        // TalkBack moves an adjustable control by a part of its range; a move is a line.
        setProgress { target ->
            if (target == range.current) return@setProgress false
            move(if (target > range.current) 1f else -1f)
            true
        }
        customActions =
            listOf(
                CustomAccessibilityAction(up) {
                    move(-1f)
                    true
                },
                CustomAccessibilityAction(down) {
                    move(1f)
                    true
                },
            )
    }
}
