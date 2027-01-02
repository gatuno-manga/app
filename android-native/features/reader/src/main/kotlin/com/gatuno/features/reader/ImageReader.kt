package com.gatuno.features.reader

import androidx.compose.animation.rememberSplineBasedDecay
import androidx.compose.foundation.gestures.rememberScrollable2DState
import androidx.compose.foundation.gestures.scrollable2D
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.scrollBy
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.designsystem.image.PageSize
import com.gatuno.designsystem.image.PageSource
import kotlinx.coroutines.launch
import kotlin.math.roundToInt

/** A page is no wider than this at 100%, as the tablet frames of #472 draw it. */
private val MaxColumn = 840.dp

/** The least height of a page that says it failed, before the font scale. */
private val FailedHeight = 240.dp

internal const val PAGE_LIST_TAG = "reader-pages"

internal fun pageTag(page: Int) = "reader-page-$page"

/** What the image reader takes from the ViewModel of the frame (decision 10). */
internal class ImagePages(
    val loader: PageLoader,
    val zoom: ImageZoom,
    val source: (Int) -> PageSource,
) {
    /** The width of a page at 100%, in pixels: what the pictures are decoded for. */
    var columnWidth = 0
}

/**
 * The image reader (`READ-C5` to `READ-C8`, `READ-C33`, `READ-C34`): the pages of [chapter] in one
 * vertical list that zooms, opened at its start page. It asks for the pages near what it shows and
 * tells the frame which page the user is on.
 */
@Composable
internal fun ImageReader(
    chapter: ReaderChapter,
    pages: ImagePages,
    events: ReaderContentEvents,
) {
    if (chapter.pages.isEmpty()) return
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val screen = constraints.maxWidth
        val viewport = constraints.maxHeight
        val base = minOf(screen, with(LocalDensity.current) { MaxColumn.roundToPx() })
        val width = (base * pages.zoom.value).roundToInt().coerceAtLeast(1)
        val failed = with(LocalDensity.current) { (FailedHeight.toPx() * fontScale).roundToInt() }
        pages.columnWidth = base
        val least = LeastSizes(base, failed)
        val shapes = chapter.pages.mapIndexed { index, page -> shapeOf(page, pages.loader.of(index), least) }
        val column = remember(shapes, width, viewport) { PageColumn(shapes, width, viewport) }
        val state = rememberReaderState(chapter, pages.zoom)
        state.fling.decay = rememberSplineBasedDecay()
        state.lay(column, ReaderView(chapter.startPage.toInt(), screen, base))
        Follow(state, pages.loader, events)
        val scope = rememberCoroutineScope()
        val current by rememberUpdatedState(state)
        val zooming = remember(pages.zoom) { Zooming(scope, pages.zoom) { current } }
        val panned = width > screen
        ZoomSurface(Gestures(state, zooming, events.onTap), panned) {
            Pages(ListContent(chapter, column, state, pages), panned)
        }
    }
}

@Composable
private fun rememberReaderState(
    chapter: ReaderChapter,
    zoom: ImageZoom,
): ImageReaderState {
    val start = chapter.startPage.toInt()
    return rememberSaveable(chapter.chapterId.value, saver = readerStateSaver(zoom)) {
        ImageReaderState(LazyListState(), zoom, Kept(start, reported = start))
    }
}

/** The width of a page at 100%, and the height of one that says it failed, in pixels. */
private data class LeastSizes(
    val column: Int,
    val failed: Int,
)

private fun shapeOf(
    page: ReaderPage,
    load: PageLoad?,
    least: LeastSizes,
): PageShape {
    val width = page.width?.toInt() ?: 0
    val height = page.height?.toInt() ?: 0
    val told = if (width > 0 && height > 0) PageRatio(width, height) else FallbackRatio
    return when (load) {
        // A page whose size was told has its parts already, so that its file changes nothing.
        null ->
            PageShape(
                told,
                if (told === FallbackRatio) emptyList() else rowsOf(PageSize(width, height, true), least.column),
            )
        PageLoad.Failed -> PageShape(told, minHeight = least.failed)
        is PageLoad.Loaded ->
            PageShape(PageRatio(load.size.width, load.size.height), rowsOf(load.size, least.column))
    }
}

/** Asks for the pages around the screen and reports the page the user is on, as the list moves. */
@Composable
private fun Follow(
    state: ImageReaderState,
    loader: PageLoader,
    events: ReaderContentEvents,
) {
    val report by rememberUpdatedState(events.onPageVisible)
    val scrolled by rememberUpdatedState(events.onScrolled)
    LaunchedEffect(state, loader) {
        var told = false
        snapshotFlow {
            val place = state.list.firstVisibleItemIndex to state.list.firstVisibleItemScrollOffset
            Triple(state.version, loader.arrivals, place)
        }.collect { (_, _, place) ->
            val (index, offset) = place
            val column = state.column ?: return@collect
            loader.want(column.around(column.scrollOf(index, offset)))
            val page = state.observe { at, scroll -> shownAll(at, scroll, loader) }
            // Before the page, so that a scroll that stays on its page is told too.
            if (!told && state.userMoved) {
                told = true
                scrolled()
            }
            page?.let(report)
            val speed = state.fling.takeCut()
            if (speed != 0f) launch { state.list.scroll { with(state.fling) { performFling(speed) } } }
        }
    }
    DisposableEffect(loader) { onDispose { loader.want(emptyList()) } }
}

private fun shownAll(
    column: PageColumn,
    scroll: Int,
    loader: PageLoader,
): Boolean =
    (column.pageAt(scroll)..column.pageAt(scroll + column.viewport - 1)).all {
        loader.of(it) is PageLoad.Loaded
    }

/** What the gestures over the pages act on. */
private data class Gestures(
    val state: ImageReaderState,
    val zooming: Zooming,
    val onTap: () -> Unit,
)

/**
 * Takes the gestures over the pages: a pinch and a double tap zoom, a single tap is the frame's,
 * and zoomed pages that are wider than the screen move in both directions at once. Until then the
 * list scrolls by itself, with its own fling and overscroll.
 */
@Composable
private fun ZoomSurface(
    gestures: Gestures,
    panned: Boolean,
    content: @Composable () -> Unit,
) {
    val current by rememberUpdatedState(gestures.state)
    val both =
        rememberScrollable2DState { delta ->
            val y = -current.list.dispatchRawDelta(-delta.y)
            Offset(current.sideways.pan(current.column?.width ?: 0, delta.x), y)
        }
    Box(
        Modifier
            .fillMaxSize()
            .pinchToZoom(gestures.zooming)
            .readerTaps(gestures.onTap, gestures.zooming::doubleTap)
            .scrollable2D(both, enabled = panned),
    ) {
        content()
    }
}

/** What the page list draws. */
private data class ListContent(
    val chapter: ReaderChapter,
    val column: PageColumn,
    val state: ImageReaderState,
    val pages: ImagePages,
)

@Composable
private fun Pages(
    content: ListContent,
    panned: Boolean,
) {
    val column = content.column
    LazyColumn(
        state = content.state.list,
        userScrollEnabled = !panned,
        flingBehavior = content.state.fling,
        modifier =
            Modifier
                .fillMaxSize()
                .testTag(PAGE_LIST_TAG)
                .then(if (panned) Modifier.scrollsBothWays(content.state) else Modifier),
    ) {
        itemsIndexed(column.parts, key = { _, part -> part.key }) { index, part ->
            val size =
                PartSize(
                    column.width,
                    part.height,
                    column.viewport,
                    pageTop = part.top - column.top(part.page),
                    pageHeight = column.height(part.page),
                )
            PagePart(content.chapter, part, content.pages, size, Modifier.sizedWhenMeasured(content, index, size))
        }
    }
}

/**
 * The size of item [index], asked of the column there is when it is measured and not of the one the
 * item was composed with, and its place from side to side.
 */
private fun Modifier.sizedWhenMeasured(
    content: ListContent,
    index: Int,
    composed: PartSize,
): Modifier =
    layout { measurable, constraints ->
        val now = content.state.measured ?: content.column
        val height = now.parts.getOrNull(index)?.height ?: composed.height
        val placed = measurable.measure(Constraints.fixed(now.width, height))
        val sideways = content.state.sideways
        layout(constraints.maxWidth, height) { placed.place(sideways.xOf(now.width).roundToInt(), 0) }
    }

/** The scroll action of a screen reader while the list itself does not take the scroll. */
private fun Modifier.scrollsBothWays(state: ImageReaderState): Modifier =
    semantics {
        scrollBy { x, y ->
            state.list.dispatchRawDelta(y)
            state.sideways.pan(state.column?.width ?: 0, -x)
            true
        }
    }
