package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderBody
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.core.ids.ImageSource
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.components.atoms.FlowImageSlot
import com.gatuno.designsystem.components.molecules.DocumentPlaceholderView
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.components.molecules.reading.readingPalette
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.theme.GatunoSpacing
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.launch
import com.gatuno.designsystem.R as DesignR

/** The test tag of the scrolling column of the text. */
internal const val TEXT_TAG = "reading-text"

/** Room for the top bar, so the title is not under it when the bars show. */
private val RoomAbove = 88.dp

/** Room for the bottom bar, so the last line can be read with the bars shown. */
private val RoomBelow = 96.dp

/** The object side of the reader and what the frame is told. */
internal data class TextSession(
    val pages: TextPages,
    val events: ReaderContentEvents,
)

/**
 * The text reader (`READ-C14`): the chapter title and the document of [chapter] in a column,
 * drawn with the reader [values] and the palette of their theme. It draws nothing until the values
 * are known, so that no place is taken from a text drawn with other ones. [footer] is drawn after
 * the last block: the [EndPanel] (`READ-C32`), which is no part of the text and does not move its end.
 */
@Composable
internal fun TextReader(
    chapter: ReaderChapter,
    values: ReadingValues?,
    session: TextSession,
    modifier: Modifier = Modifier,
    footer: (@Composable () -> Unit)? = session.events.end,
) {
    val body = chapter.body as? ReaderBody.Text ?: return
    if (values == null) return
    val look = textLook(values, readingPalette(values.theme))
    ImagePathsProvider(session.pages, session.pages.fetchContext) {
        Box(modifier.fillMaxSize().clearOfSystemBars()) {
            TextColumn(chapter, body, Drawing(look, session, footer))
            if (values.rulerOn) TextRuler(look)
        }
    }
}

/** A chapter too large to be parsed has no document to draw. */
@Composable
internal fun TextTooLarge(onBack: () -> Unit) {
    DocumentPlaceholderView(
        message = stringResource(R.string.reader_load_text_too_large),
        detail = "",
        actionLabel = stringResource(DesignR.string.error_back),
        onAction = onBack,
        modifier = Modifier.clearOfSystemBars(),
    )
}

private data class Drawing(
    val look: TextLook,
    val session: TextSession,
    val footer: (@Composable () -> Unit)?,
)

/** What the column keeps of its images, by list index. */
internal class Images {
    /** Which are there or failed. */
    val settled = mutableStateMapOf<Int, Boolean>()

    /** Their sizes, so one that comes back to the screen has its room at once. */
    val shapes = mutableStateMapOf<Int, IntSize>()

    /** What the atom of the image at [index] keeps and tells; [broken] takes a file that did not decode. */
    fun slot(
        index: Int,
        content: PieceContent,
        broken: (ImageSource) -> Unit,
    ) = FlowImageSlot(
        shape = shapes[index],
        onShape = { shapes[index] = it },
        onSettle = { failure ->
            settled[index] = true
            if (content is PieceContent.Image && failure.isUndecodable()) broken(content.reference)
        },
    )
}

@Composable
private fun TextColumn(
    chapter: ReaderChapter,
    body: ReaderBody.Text,
    drawing: Drawing,
) {
    val map = remember(chapter.chapterId, body.document) { TextMap(piecesOf(body.document.blocks)) }
    val images = remember(map) { Images() }
    val anchor =
        rememberSaveable(chapter.chapterId.value, stateSaver = Anchor.Saver) {
            mutableStateOf(Anchor.opening(TextSpot.of(body.start)))
        }
    val view = remember(map, anchor) { PlaceView(LazyListState(), map, anchor) }
    KeepPlace(view, TextSpot.of(body.start), drawing, images)
    val title =
        chapter.title?.takeIf { it.isNotBlank() }
            ?: stringResource(R.string.reader_reading_chapter_number, chapterNumberText(chapter.number))
    Pieces(title, view, drawing, images)
}

@Composable
private fun Pieces(
    title: String,
    view: PlaceView,
    drawing: Drawing,
    images: Images,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    EndArrival(view.list, { view.list.isScrollInProgress }, drawing.session.events.onEnd)
    LazyColumn(
        Modifier.fillMaxSize().testTag(TEXT_TAG),
        view.list,
        contentPadding = PaddingValues(top = RoomAbove, bottom = RoomBelow),
    ) {
        item { Line(drawing.look) { Title(title, drawing.look) } }
        itemsIndexed(view.map.pieces) { at, piece ->
            val index = at + TITLE_ITEMS
            val slot = images.slot(index, piece.content) { scope.launch { drawing.session.pages.undecodable(it) } }
            Line(drawing.look) { TextPiece(piece, drawing.look, PieceEvents({ openLink(context, it) }, slot)) }
        }
        drawing.footer?.let { item(END_KEY) { Line(drawing.look, it) } }
    }
}

/** A failure that is not the core's: the file was there and did not decode. */
private fun Throwable?.isUndecodable() = this != null && this !is ReaderPageException && this !is ErrorCode

/** One item of the column, which is centred and as wide as the text may be. */
@Composable
private fun Line(
    look: TextLook,
    content: @Composable () -> Unit,
) {
    Box(Modifier.fillMaxWidth().padding(horizontal = GatunoSpacing.x2l), Alignment.TopCenter) {
        Column(Modifier.widthIn(max = look.column).fillMaxWidth()) { content() }
    }
}

@Composable
private fun Title(
    title: String,
    look: TextLook,
) {
    Text(title, Modifier.fillMaxWidth().semantics { heading() }, style = look.title)
}

/** Runs the [PlaceKeeper] of the list of [view]. */
@Composable
private fun KeepPlace(
    view: PlaceView,
    start: TextSpot,
    drawing: Drawing,
    images: Images,
) {
    val density = LocalDensity.current
    val (pages, events) = drawing.session
    val inputs by rememberUpdatedState(
        Inputs(
            look = drawing.look,
            scrolled = events.onScrolled,
            start = start,
            gap = { index ->
                val piece = view.map.pieces.getOrNull(index - TITLE_ITEMS)
                with(density) { piece?.gap?.height?.roundToPx() ?: 0 }
            },
            pending = { index ->
                val piece = view.map.pieces.getOrNull(index - TITLE_ITEMS)
                piece?.content is PieceContent.Image && images.settled[index] != true
            },
            report = { first, last, moved ->
                // The bars follow a scroll, and a text that is all on the screen was read to its end.
                val all = first == TextSpot.TOP && last == view.map.end
                val shown = events.onPageVisible.takeIf { moved == Moved.Scrolled || all }
                pages.visible(first.place(), last.place(), shown)
            },
        ),
    )
    Running(remember(view, pages) { PlaceKeeper(view, pages) { inputs } }, events.starts)
}

@Composable
private fun Running(
    keeper: PlaceKeeper,
    starts: ReceiveChannel<Unit>,
) {
    LaunchedEffect(keeper) { keeper.keep() }
    LaunchedEffect(keeper, starts) { starts.receiveAsFlow().collect { keeper.toStart() } }
    // Not at the end of the effect: that runs later, when the object may be closed already.
    DisposableEffect(keeper) { onDispose { keeper.leave() } }
}
