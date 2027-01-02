package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing

/** The key of the item of a list that holds the [EndPanel]. */
internal const val END_KEY = "end"

/** The widest the panel is under pages, as the tablet frames draw it. */
private val MaxWidth = 512.dp

/** The height of the bottom bar and the pill over it, and what each whole step of the font scale adds. */
private val RoomBelow = 96.dp
private val RoomForText = 48.dp

/**
 * The [end] of an image chapter, after its last page. It is as wide as the screen allows whatever
 * the zoom, and leaves room for the bottom bar, which is over it at the end. [onHeight] is told its
 * height.
 */
internal fun LazyListScope.endUnderPages(
    end: (@Composable () -> Unit)?,
    onHeight: (Int) -> Unit,
) {
    if (end == null) return
    item(END_KEY) {
        val larger = (LocalDensity.current.fontScale - 1f).coerceAtLeast(0f)
        Box(
            Modifier
                .fillMaxWidth()
                .onSizeChanged { onHeight(it.height) }
                .windowInsetsPadding(barInsets().only(WindowInsetsSides.Bottom + WindowInsetsSides.Horizontal))
                .padding(bottom = RoomBelow + RoomForText * larger)
                .padding(horizontal = GatunoSpacing.x2l),
            Alignment.TopCenter,
        ) {
            Box(Modifier.widthIn(max = MaxWidth)) { end() }
        }
    }
}

/**
 * Tells [onEnd] when the panel under [list] comes onto the screen while [moving] took the reader
 * there: the end of the chapter was reached. A chapter that opens with it on the screen did not.
 */
@Composable
internal fun EndArrival(
    list: LazyListState,
    moving: () -> Boolean,
    onEnd: () -> Unit,
) {
    val arrived by rememberUpdatedState(onEnd)
    val scrolling by rememberUpdatedState(moving)
    LaunchedEffect(list) {
        var before = false
        snapshotFlow { scrolling() to list.layoutInfo.visibleItemsInfo.any { it.key == END_KEY } }
            .collect { (moves, there) ->
                if (moves && !there) before = true
                if (there && before) {
                    before = false
                    arrived()
                }
            }
    }
}
