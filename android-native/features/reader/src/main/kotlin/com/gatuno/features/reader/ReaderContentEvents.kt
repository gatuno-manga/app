package com.gatuno.features.reader

import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.designsystem.components.molecules.Notices
import com.gatuno.featureapi.window.HideSystemBars
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ReceiveChannel

/**
 * What the content of a chapter is given to plug into the frame (`READ-C9`). The frame already
 * toggles the bars on a single tap of anything the content does not handle. A content that takes
 * double taps uses `Modifier.readerTaps(onTap, onDoubleTap)` where it takes them, so the single
 * tap waits for the double-tap timeout. [onPageVisible] says which page is on screen, and
 * [onScrolled] that the user moved the content, also when the page stays the same. The content
 * goes to the start of the chapter, as a move of the user, each time [starts] gives something. It
 * draws [end] after what ends the chapter, and says [onEnd] when the user gets there.
 */
@Immutable
internal data class ReaderContentEvents(
    val onTap: () -> Unit,
    val onPageVisible: (Int) -> Unit,
    val onScrolled: () -> Unit = {},
    val starts: ReceiveChannel<Unit> = NoStarts,
    val end: (@Composable () -> Unit)? = null,
    val onEnd: () -> Unit = {},
)

private val NoStarts: ReceiveChannel<Unit> = Channel()

@Composable
internal fun ReaderContent(
    chapter: ReaderChapter,
    actions: ReaderActions,
    slots: ReaderSlots,
) {
    var barsShown by rememberSaveable { mutableStateOf(false) }
    // The page the content last said is on screen, which the bars show.
    var page by rememberSaveable(chapter.chapterId.value, chapter.startPage.toInt()) { mutableStateOf<Int?>(null) }
    val notice = remember { SnackbarHostState() }
    val starts = remember { Channel<Unit>(Channel.CONFLATED) }
    // The bars come back once at the end of the chapter (DESIGN.md, immersive reading).
    var endReached by rememberSaveable(chapter.chapterId.value) { mutableStateOf(false) }
    val events =
        ReaderContentEvents(
            onTap = { barsShown = !barsShown },
            onPageVisible = {
                page = it
                actions.onPageVisible(it)
            },
            onScrolled = actions.onScrolled,
            starts = starts,
            end = { EndPanel(chapter, actions) },
            onEnd = { barsShown = (barsShown || !endReached).also { endReached = true } },
        )
    // With no bar of the reader there is none of the system either (the immersive frames of #472).
    if (!barsShown) HideSystemBars()
    Box(Modifier.fillMaxSize()) {
        ContentBody(chapter, slots, events, barsShown)
        ReaderOverlay(Bars(barsShown, PagePosition.of(chapter, page)), chapter, actions) { Notices(notice) }
    }
    ResumeNotice(chapter, actions.opensWhereLeft, notice, starts)
}

/** The slot of the content type of [chapter], where a tap shows and hides the bars. */
@Composable
private fun ContentBody(
    chapter: ReaderChapter,
    slots: ReaderSlots,
    events: ReaderContentEvents,
    barsShown: Boolean,
) {
    val label =
        stringResource(if (barsShown) R.string.reader_reading_hide_controls else R.string.reader_reading_show_controls)
    Box(
        Modifier
            .fillMaxSize()
            .readerTaps(events.onTap)
            // The tap has no semantics of its own: this is how a screen reader shows the bars.
            .semantics {
                // A name for the node while nothing else on it says what the click brings.
                if (!barsShown) contentDescription = label
                onClick(label) {
                    events.onTap()
                    true
                }
            },
    ) {
        when (chapter.contentType) {
            ReaderContentType.IMAGE -> slots.image(chapter, events)
            ReaderContentType.TEXT -> slots.text(chapter, events)
            ReaderContentType.DOCUMENT -> slots.document(chapter, events)
        }
    }
}

/**
 * The taps of a reader content (`READ-C9`): [onTap] for a single one. With [onDoubleTap] a single tap
 * is confirmed only after the double-tap timeout of the system, and a double tap does not call it.
 */
@Composable
internal fun Modifier.readerTaps(
    onTap: () -> Unit,
    onDoubleTap: ((Offset) -> Unit)? = null,
): Modifier {
    val tap by rememberUpdatedState(onTap)
    val doubleTap by rememberUpdatedState(onDoubleTap)
    val takesTwo = onDoubleTap != null
    return pointerInput(takesTwo) {
        detectTapGestures(
            onTap = { tap() },
            onDoubleTap = if (takesTwo) ({ at: Offset -> doubleTap?.invoke(at) }) else null,
        )
    }
}
