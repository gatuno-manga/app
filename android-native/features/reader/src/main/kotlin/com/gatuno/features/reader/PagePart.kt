package com.gatuno.features.reader

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.designsystem.components.atoms.PageLoading
import com.gatuno.designsystem.components.atoms.PageTileImage
import com.gatuno.designsystem.components.molecules.PageFailedView
import com.gatuno.designsystem.image.PageSize
import com.gatuno.designsystem.image.PageTile
import com.gatuno.designsystem.theme.LocalGatunoColors
import kotlinx.coroutines.launch
import com.gatuno.designsystem.R as DesignR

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
    val room = with(LocalDensity.current) { minOf(size.height, size.viewport).toDp() }
    Box(modifier.testTag(pageTag(part.page))) {
        when (val load = pages.loader.of(part.page)) {
            null -> PageLoading(blurhash, room, Modifier.fillMaxSize())
            PageLoad.Failed -> FailedPage(part.page, pages.loader, room)
            is PageLoad.Loaded ->
                LoadedPart(LoadedPage(chapter, part, load.size), pages) {
                    if (part.part == 0) {
                        PageLoading(blurhash, room, Modifier.fillMaxSize())
                    } else {
                        // A later part of a tall page that is still decoded: the ground of a page, no hole.
                        Box(Modifier.fillMaxSize().background(LocalGatunoColors.current.text10))
                    }
                }
        }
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
            onAction = { loader.retry(page) },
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
        decoded = IntSize(page.source.width / row.sample, row.lines.count() / row.sample),
        onFail = { failure ->
            // A file that is there and does not decode is told to the reader object, which drops it.
            if (failure !is ReaderPageException && failure !is ErrorCode) scope.launch { from.undecodable() }
            pages.loader.failed(number)
        },
        modifier = Modifier.fillMaxSize(),
        placeholder = placeholder,
    )
}
