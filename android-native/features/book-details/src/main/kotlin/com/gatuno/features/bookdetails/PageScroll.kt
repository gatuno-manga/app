package com.gatuno.features.bookdetails

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.Stable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.designsystem.window.WindowClass
import kotlinx.coroutines.flow.first

/** The items around the chapters: the info of the book, the tab, the downloads, the controls, and the end. */
private const val ITEMS_AROUND = 5

/** How many rows before the end the next page is asked for. */
private const val ROWS_AHEAD = 6

/**
 * Where the page is. [list] scrolls the whole page in one column, and the chapters alone beside the
 * [info] of the book in two panes. The items are the same in both, so the place outlives a rotation.
 */
@Stable
internal class PageScroll(
    val list: LazyListState,
    val info: ScrollState,
    private val window: WindowClass,
) {
    /** Where the title of the book starts and ends, from the top of its info, in px. */
    var titleTop by mutableIntStateOf(Int.MAX_VALUE)
    var titleBottom by mutableIntStateOf(Int.MAX_VALUE)

    /** Whether the title of the header reached the top bar, which then hides what goes under it. */
    val atTitle: Boolean by derivedStateOf { scrolledTo(titleTop) }

    /** Whether the whole title of the header went under the top bar, which then shows it. */
    val pastTitle: Boolean by derivedStateOf { scrolledTo(titleBottom) }

    private fun scrolledTo(place: Int): Boolean =
        when {
            window == WindowClass.Expanded -> info.value >= place
            else -> list.firstVisibleItemIndex > 0 || list.firstVisibleItemScrollOffset >= place
        }

    /** How far the top of the page was scrolled away, in px; null when nothing of its info shows. */
    fun infoOffset(): Int? = if (list.firstVisibleItemIndex == 0) list.firstVisibleItemScrollOffset else null
}

@Composable
internal fun rememberPageScroll(window: WindowClass): PageScroll {
    val list = rememberLazyListState()
    val info = rememberScrollState()
    if (window == WindowClass.Expanded) {
        // The info is an item of no height here: how far it was scrolled in one column says nothing.
        LaunchedEffect(list) { if (list.firstVisibleItemIndex == 0) list.scrollToItem(0) }
    }
    return remember(list, info, window) { PageScroll(list, info, window) }
}

/**
 * Asks once for the next page when the end of the list comes within [ROWS_AHEAD] rows of the screen,
 * and again after that page. A first page shorter than the screen goes on by itself.
 */
@Composable
internal fun PageNearTheEnd(
    list: LazyListState,
    details: BookDetailsContent?,
    onMore: () -> Unit,
) {
    val chapters = details?.chapters?.size ?: 0
    val more = details?.paging == BookDetailsPaging.More
    val ask by rememberUpdatedState(onMore)
    LaunchedEffect(list, more, chapters) {
        if (!more) return@LaunchedEffect
        if (chapters > 0) snapshotFlow { list.isNearTheEndOf(chapters) }.first { it }
        ask()
    }
}

/** False for a layout that is not yet the one of these [chapters]. */
private fun LazyListState.isNearTheEndOf(chapters: Int): Boolean {
    val layout = layoutInfo
    val last = layout.visibleItemsInfo.lastOrNull()?.index ?: return false
    return layout.totalItemsCount == chapters + ITEMS_AROUND && last >= layout.totalItemsCount - 1 - ROWS_AHEAD
}
