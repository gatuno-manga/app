package com.gatuno.features.home.components.organisms

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.HomeBook
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeSectionError
import com.gatuno.core.ffi.HomeVisibility
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.molecules.book.BookGridCard
import com.gatuno.designsystem.error.throttledMessageRes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.home.HomeActions
import com.gatuno.features.home.HomeLayout
import com.gatuno.features.home.booksList
import com.gatuno.features.home.components.molecules.BookCardSkeleton
import com.gatuno.features.home.components.molecules.RefreshFailedLine
import com.gatuno.features.home.components.molecules.SectionHeader
import com.gatuno.features.home.pressed
import com.gatuno.features.home.retryState
import com.gatuno.features.home.summary
import com.gatuno.designsystem.R as DesignR

/** What the focus ring of a card takes outside it; the row cuts what leaves its sides. */
private val FocusRingRoom = GatunoSpacing.xs

/**
 * A section of the home: its heading, the retry line when its refresh failed (`HOME-G3`) and the
 * books, or skeletons on the first load. "View all" opens the books list on a section that is a
 * sort of it, and the reading history on continue reading (`HOME-G4`).
 */
@Composable
internal fun BookRow(
    row: HomeRow,
    section: HomeSection,
    layout: HomeLayout,
    actions: HomeActions,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier,
        verticalArrangement = Arrangement.spacedBy(if (layout.compact) GatunoSpacing.sm else GatunoSpacing.xs),
    ) {
        SectionHeader(
            title = stringResource(row.title),
            layout = layout,
            onViewAll = viewAll(row, section, actions),
        )
        if (section.visibility == HomeVisibility.LOADING) {
            LoadingCards(layout)
        } else {
            if (section.error != null) {
                RefreshFailedLine(layout, actions.retry, retry = section.retryState(), reason = section.reason())
            }
            Cards(row.name, section, layout, actions)
        }
    }
}

private fun viewAll(
    row: HomeRow,
    section: HomeSection,
    actions: HomeActions,
): (() -> Unit)? =
    if (row == HomeRow.ContinueReading) {
        { actions.open(Destination.LatestReads) }
    } else {
        section.sort?.let { sort -> { actions.open(sort.booksList()) } }
    }

/** On a phone the row runs off the edge of the window; from medium up it fits between the edges. */
@Composable
private fun Cards(
    name: String,
    section: HomeSection,
    layout: HomeLayout,
    actions: HomeActions,
) {
    val row = rememberLazyListState()
    KeepStart(row, section.books.firstOrNull()?.bookId)
    LazyRow(
        modifier = Modifier.fillMaxWidth().rowEdges(layout),
        state = row,
        contentPadding = rowPadding(layout),
        horizontalArrangement = Arrangement.spacedBy(layout.cardGap),
    ) {
        // A refresh moves the card of a book with its book, so it never changes under a finger.
        items(section.books, key = { it.bookId.value }) { book -> Card(name, book, layout, actions) }
    }
}

/** A new state brings new records, so a card that is equal to the last one is not drawn again. */
@Composable
private fun Card(
    name: String,
    book: HomeBook,
    layout: HomeLayout,
    actions: HomeActions,
) {
    val open = remember(book, actions) { { actions.open(Destination.BookDetails(book.bookId)) } }
    val press = remember(book, actions) { { actions.showActions(book.pressed(name)) } }
    BookGridCard(
        book = book.summary(name),
        onClick = open,
        modifier = Modifier.width(layout.cardWidth),
        onLongPress = press,
    )
}

/**
 * With keys, a row keeps its [first] book where it is when a refresh puts another one before it,
 * which would leave the new one out of sight. A row that rests at its start stays there; one
 * that was scrolled, or that a finger moves, keeps its books in place.
 */
@Composable
private fun KeepStart(
    row: LazyListState,
    first: BookId?,
) {
    val drawn = remember(row) { mutableStateOf(first) }
    SideEffect {
        if (first == drawn.value) return@SideEffect
        drawn.value = first
        if (!row.canScrollBackward && !row.isScrollInProgress) row.requestScrollToItem(0)
    }
}

/** The skeletons of a first load: one item for a screen reader, which says the section is loading. */
@Composable
private fun LoadingCards(layout: HomeLayout) {
    val loading = stringResource(DesignR.string.common_loading)
    LazyRow(
        modifier =
            Modifier
                .fillMaxWidth()
                .clearAndSetSemantics { contentDescription = loading }
                .rowEdges(layout),
        contentPadding = rowPadding(layout),
        horizontalArrangement = Arrangement.spacedBy(layout.cardGap),
        userScrollEnabled = false,
    ) {
        items(layout.cards) { BookCardSkeleton(layout.cardWidth) }
    }
}

private fun Modifier.rowEdges(layout: HomeLayout): Modifier =
    if (layout.compact) this else padding(horizontal = layout.edge - FocusRingRoom)

private fun rowPadding(layout: HomeLayout): PaddingValues =
    if (layout.compact) PaddingValues(horizontal = layout.edge) else PaddingValues(horizontal = FocusRingRoom)

/** The sentence of a refresh that says why: "too many requests". */
@StringRes
private fun HomeSection.reason(): Int? = throttledMessageRes((error as? HomeSectionError.Failed)?.code)
