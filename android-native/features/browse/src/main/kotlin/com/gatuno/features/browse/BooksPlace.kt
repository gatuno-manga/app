package com.gatuno.features.browse

import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableIntState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseState
import com.gatuno.featureapi.TabReselected
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.flow.first

/** The controls are the first item of the grid, so book `n` is item `n + 1`. */
internal const val ITEMS_BEFORE_BOOKS = 1

/** The books and the footer, which is always an item, so that the count says which books are laid out. */
internal const val ITEMS_AFTER_BOOKS = 1

/** How many rows before the end the next page is asked for. */
private const val ROWS_AHEAD = 2

/** The farthest book the list pages back to after process death: ten pages, one after the other. */
private const val FARTHEST_RESTORED = 200

/**
 * Asks for the next page while the end of the list is within [ROWS_AHEAD] rows of the screen.
 *
 * It reads the layout and does not wait for a scroll, so a first page shorter than the screen goes
 * on by itself, and it starts again when paging does: after each page, and after the link is back.
 */
@Composable
internal fun PageNearTheEnd(
    grid: LazyGridState,
    state: BrowseState,
    columns: Int,
    onCommand: (BooksCommand) -> Unit,
) {
    val books = state.books.size
    val pages = pagesOnScroll(state)
    val command by rememberUpdatedState(onCommand)
    LaunchedEffect(grid, pages, books, columns) {
        if (!pages) return@LaunchedEffect
        snapshotFlow { grid.showsTheEndOf(books, columns) }.filter { it }.collect { command(BooksCommand.More) }
    }
}

/** False for a layout that is not yet the one of these [books]. */
private fun LazyGridState.showsTheEndOf(
    books: Int,
    columns: Int,
): Boolean {
    val layout = layoutInfo
    val last = layout.visibleItemsInfo.lastOrNull()?.index ?: return false
    val laidOut = layout.totalItemsCount == books + ITEMS_BEFORE_BOOKS + ITEMS_AFTER_BOOKS
    return laidOut && last - ITEMS_BEFORE_BOOKS >= books - 1 - columns * ROWS_AHEAD
}

/** What the list was asked for, by value: another one starts at the top. */
private data class Asked(
    val search: String,
    val sort: BrowseListSort,
    val filters: List<String>,
)

private fun askedOf(state: BrowseState): Asked =
    Asked(state.query.search.trim(), state.query.sort, state.activeFilters.map { it.id })

/** Goes to the top when the current tab is tapped again and when the books asked for are others. */
@Composable
internal fun BackToTheTop(
    grid: LazyGridState,
    state: BrowseState,
    reselected: TabReselected,
) {
    var seen by remember { mutableIntStateOf(reselected.count) }
    LaunchedEffect(reselected.count) {
        if (reselected.count != seen) {
            seen = reselected.count
            grid.animateScrollToItem(0)
        }
    }
    val asked = askedOf(state)
    var shown by remember { mutableStateOf(asked) }
    LaunchedEffect(asked) {
        if (asked != shown) {
            shown = asked
            grid.scrollToItem(0)
        }
    }
}

/** What [KeepThePlace] needs of the state. */
@Immutable
private data class Progress(
    val books: Int,
    val pages: Boolean,
    val body: BooksBody,
)

/**
 * After process death the books are loaded again from page 1, so the place the grid was at is not
 * there yet. This pages to it and goes there, unless the person scrolls or asks for other books
 * first. A rotation keeps the books, and the grid its place, with nothing done here.
 */
@Composable
internal fun KeepThePlace(
    grid: LazyGridState,
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
) {
    // Saved, so that the way back goes on when the process dies again during it.
    val item = rememberSaveable { mutableIntStateOf(0) }
    // Read before the first layout, which moves the grid to an item that exists.
    val offset =
        remember {
            if (item.intValue == 0) item.intValue = grid.placeWithout(state.books.size)
            grid.firstVisibleItemScrollOffset
        }
    if (item.intValue != 0) WayBack(grid, state, Place(item, offset), onCommand)
}

/** The [item] to go back to, 0 when there is none, and how far it was scrolled past. */
@Immutable
private class Place(
    val item: MutableIntState,
    val offset: Int,
)

@Composable
private fun WayBack(
    grid: LazyGridState,
    state: BrowseState,
    place: Place,
    onCommand: (BooksCommand) -> Unit,
) {
    var item by place.item
    val command by rememberUpdatedState(onCommand)
    val asked = askedOf(state)
    val opened = remember { asked }
    LaunchedEffect(Unit) {
        grid.interactionSource.interactions.first { it is DragInteraction.Start }
        item = 0
    }
    val progress = Progress(state.books.size, pagesOnScroll(state), bodyOf(state))
    LaunchedEffect(progress, asked) {
        when {
            asked != opened -> item = 0
            progress.books == 0 -> if (progress.body.isAnAnswer()) item = 0
            progress.books < item && progress.pages -> command(BooksCommand.More)
            progress.books >= item || progress.body.isAnAnswer() -> {
                grid.scrollToItem(minOf(item, progress.books), place.offset)
                item = 0
            }
        }
    }
}

private fun LazyGridState.placeWithout(books: Int): Int =
    if (firstVisibleItemIndex > books) minOf(firstVisibleItemIndex, FARTHEST_RESTORED) else 0

private fun BooksBody.isAnAnswer(): Boolean = this != BooksBody.Loading && this != BooksBody.Listed(BooksFooter.Loading)
