package com.gatuno.features.browse.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.coerceAtLeast
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseBook
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.TabReselected
import com.gatuno.features.browse.BackToTheTop
import com.gatuno.features.browse.BooksActions
import com.gatuno.features.browse.BooksBody
import com.gatuno.features.browse.BooksLayout
import com.gatuno.features.browse.BooksSheet
import com.gatuno.features.browse.KeepThePlace
import com.gatuno.features.browse.PageBottom
import com.gatuno.features.browse.PageNearTheEnd
import com.gatuno.features.browse.SheetOpeners
import com.gatuno.features.browse.bodyOf
import com.gatuno.features.browse.components.molecules.ActiveFilters
import com.gatuno.features.browse.components.molecules.BookItem
import com.gatuno.features.browse.components.molecules.BookItemActions
import com.gatuno.features.browse.components.molecules.BookSkeleton
import com.gatuno.features.browse.components.molecules.BooksControls
import com.gatuno.features.browse.components.molecules.BooksEnd
import com.gatuno.features.browse.components.molecules.SavedBooksNote
import com.gatuno.features.browse.failureReason
import com.gatuno.features.browse.listsSavedBooks
import com.gatuno.features.browse.pressed
import com.gatuno.features.browse.summary

private const val SKELETON_ROWS = 4
private val SmallestView = 240.dp

/** What the list draws, and who opens its sheets. */
@Immutable
internal class BooksListContent(
    val state: BrowseState,
    val openers: SheetOpeners,
    val onOpenSheet: (BooksSheet) -> Unit,
)

/**
 * The page of the books list, one vertical scroll at every width and in the three layouts: the
 * controls with the chips and the saved-books note, then the books and what follows them, or the
 * view that says why there are none. The controls are one item, so every book keeps its place in
 * the scroll when the chips or the note come and go.
 */
@Composable
internal fun BooksList(
    content: BooksListContent,
    actions: BooksActions,
    reselected: TabReselected,
    modifier: Modifier = Modifier,
) {
    val grid = rememberLazyGridState()
    KeepThePlace(grid, content.state, reselected, actions.send)
    BackToTheTop(grid, content.state, reselected)
    val bottom = remember { PageBottom() }
    BoxWithConstraints(modifier.fillMaxSize().then(bottom.follow)) {
        // Until the choice of the device is read there is nothing to lay the books out with.
        val layout = content.state.layout?.let { BooksLayout(currentWindowClass(), maxWidth, it) }
        if (layout != null) PageNearTheEnd(grid, content.state, layout.columns, actions.send)
        BooksGrid(content, actions, GridPlace(grid, layout, maxHeight, GatunoSpacing.x2l + bottom.covered()))
    }
}

/** Where the books go: [height] is the page's, and [bottom] the space kept free under the last book. */
@Immutable
private data class GridPlace(
    val grid: LazyGridState,
    val layout: BooksLayout?,
    val height: Dp,
    val bottom: Dp,
)

@Composable
private fun BooksGrid(
    content: BooksListContent,
    actions: BooksActions,
    place: GridPlace,
) {
    var controls by remember { mutableIntStateOf(0) }
    val top = GatunoSpacing.sm
    val used = top + with(LocalDensity.current) { controls.toDp() } + BooksLayout.Gap + place.bottom
    val books = place.layout?.let { BooksRoom(it, (place.height - used).coerceAtLeast(SmallestView)) }
    val edge = currentWindowClass().edge
    LazyVerticalGrid(
        columns = GridCells.Fixed(place.layout?.columns ?: 1),
        modifier = Modifier.fillMaxSize(),
        state = place.grid,
        contentPadding = PaddingValues(start = edge, end = edge, top = top, bottom = place.bottom),
        verticalArrangement = Arrangement.spacedBy(BooksLayout.Gap),
        horizontalArrangement = Arrangement.spacedBy(BooksLayout.Gap),
    ) {
        wide("controls") { ListHeader(content, actions, Modifier.onSizeChanged { controls = it.height }) }
        if (books != null) body(content.state, books, actions)
    }
}

/** How the books are laid out, and the height of a view that takes their place. */
@Immutable
private class BooksRoom(
    val layout: BooksLayout,
    val view: Dp,
)

/** An item as wide as the page. */
private fun LazyGridScope.wide(
    key: String,
    content: @Composable () -> Unit,
) = item(key = key, span = { GridItemSpan(maxLineSpan) }, contentType = key) { content() }

private fun LazyGridScope.body(
    state: BrowseState,
    room: BooksRoom,
    actions: BooksActions,
) {
    when (val body = bodyOf(state)) {
        is BooksBody.Listed -> {
            items(state.books, key = { it.bookId.value }, contentType = { "book" }) {
                Book(it, room.layout.mode, actions)
            }
            wide("end") { BooksEnd(body.footer, actions.send, reason = state.failureReason()) }
        }
        BooksBody.Loading -> skeletons(room.layout)
        else -> wide("view") { BooksView(body, actions.send, Modifier.height(room.view), state.failureReason()) }
    }
}

private fun LazyGridScope.skeletons(layout: BooksLayout) {
    items(layout.columns * SKELETON_ROWS, contentType = { "skeleton" }) {
        BookSkeleton(layout.mode, layout.cell, first = it == 0)
    }
}

/** A new state of the list brings new records, so the card gets a value that is equal to the last one. */
@Composable
private fun Book(
    book: BrowseBook,
    mode: BrowseLayoutMode,
    actions: BooksActions,
) {
    val presses =
        remember(book, actions) {
            BookItemActions(
                open = { actions.open(Destination.BookDetails(book.bookId)) },
                showActions = { actions.showActions(book.pressed()) },
            )
        }
    BookItem(book.summary(), mode, presses)
}

@Composable
private fun ListHeader(
    content: BooksListContent,
    actions: BooksActions,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        BooksControls(content.state, content.openers, content.onOpenSheet)
        if (content.state.activeFilters.isNotEmpty()) ActiveFilters(content.state, actions.send)
        if (listsSavedBooks(content.state)) SavedBooksNote(content.state)
    }
}
