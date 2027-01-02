package com.gatuno.features.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderPage
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.designsystem.components.atoms.PageLoading
import com.gatuno.designsystem.components.atoms.PageTileImage
import com.gatuno.designsystem.components.molecules.PageFailedView
import com.gatuno.designsystem.image.PageSize
import com.gatuno.designsystem.image.PageTile
import kotlinx.coroutines.launch
import kotlin.math.roundToInt
import com.gatuno.designsystem.R as DesignR

/** The least height of a page that says it failed, before the font scale. */
private val FailedHeight = 240.dp

/** The width of a page at 100%, and the height of one that says it failed, in pixels. */
internal data class LeastSizes(
    val column: Int,
    val failed: Int,
)

/** The [LeastSizes] of a page [column] pixels wide, at the density and the font scale of the screen. */
@Composable
internal fun leastSizes(column: Int): LeastSizes =
    with(LocalDensity.current) { LeastSizes(column, (FailedHeight.toPx() * fontScale).roundToInt()) }

internal fun shapeOf(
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

/** One item of the page list: a page that loads, one that failed, or a picture of it. */
@Composable
internal fun PagePart(
    chapter: ReaderChapter,
    part: Part,
    pages: ImagePages,
    size: PartSize,
    modifier: Modifier = Modifier,
) {
    val blurhash = chapter.pages[part.page].blurHash
    // What shows before the file is there stays on the screen, however tall the page is.
    val room = with(LocalDensity.current) { minOf(size.pageHeight, size.viewport).toDp() }
    val ground: @Composable () -> Unit = { PageGround(blurhash, size, room) }
    Box(modifier.testTag(pageTag(part.page))) {
        when (val load = pages.loader.of(part.page)) {
            null -> ground()
            PageLoad.Failed -> FailedPage(part.page, pages.loader, room)
            is PageLoad.Loaded -> LoadedPart(LoadedPage(chapter, part, load.size), pages, ground)
        }
    }
}

/** This item's share of what the whole page shows while it loads. */
@Composable
private fun PageGround(
    blurhash: String?,
    size: PartSize,
    room: Dp,
) {
    val density = LocalDensity.current
    Box(Modifier.fillMaxSize().clipToBounds()) {
        PageLoading(
            blurhash,
            room,
            with(density) {
                Modifier
                    .fillMaxWidth()
                    .wrapContentHeight(Alignment.Top, unbounded = true)
                    .height(size.pageHeight.toDp())
                    .offset(y = -size.pageTop.toDp())
            },
        )
    }
}

@Composable
private fun FailedPage(
    page: Int,
    loader: PageLoader,
    room: Dp,
) {
    Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.surface)) {
        PageFailedView(
            message = stringResource(R.string.reader_load_page_failed, page + 1),
            actionLabel = stringResource(DesignR.string.error_retry),
            onAction = loader::retryFailed,
            modifier = Modifier.fillMaxWidth().heightIn(min = room).align(Alignment.TopCenter),
        )
    }
}

/** An item of a page whose file is there, of [source] pixels. */
private data class LoadedPage(
    val chapter: ReaderChapter,
    val part: Part,
    val source: PageSize,
)

@Composable
private fun LoadedPart(
    page: LoadedPage,
    pages: ImagePages,
    placeholder: @Composable () -> Unit,
) {
    // The column is the only thing that knows the rows; a page it has not cut yet is one part.
    val rows = rowsOf(page.source, pages.columnWidth)
    val row = rows.getOrNull(page.part.part) ?: return
    val scope = rememberCoroutineScope()
    val number = page.part.page
    val from = pages.source(number)
    PageTileImage(
        tile =
            PageTile(
                page = "${page.chapter.chapterId.value}:$number",
                rows = row,
                source = from,
            ),
        decoded = decodedSize(page.source, row, pages.columnWidth),
        onFail = { failure ->
            // A file that is there and does not decode is told to the reader object, which drops it.
            if (failure !is ReaderPageException && failure !is ErrorCode) scope.launch { from.undecodable() }
            pages.loader.failed(number, failure)
        },
        modifier = Modifier.fillMaxSize(),
        placeholder = placeholder,
    )
}
