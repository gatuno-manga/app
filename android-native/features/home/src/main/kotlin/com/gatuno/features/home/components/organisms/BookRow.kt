package com.gatuno.features.home.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeVisibility
import com.gatuno.designsystem.components.molecules.book.BookGridCard
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.home.HomeActions
import com.gatuno.features.home.HomeLayout
import com.gatuno.features.home.booksList
import com.gatuno.features.home.components.molecules.BookCardSkeleton
import com.gatuno.features.home.components.molecules.RefreshFailedLine
import com.gatuno.features.home.components.molecules.SectionHeader
import com.gatuno.features.home.summary
import com.gatuno.designsystem.R as DesignR

/**
 * A section of the home: its heading, the retry line when its refresh failed (`HOME-G3`) and the
 * books, or skeletons on the first load. "View all" shows on a section that is a sort of the books
 * list, so not on continue reading (`HOME-G4`).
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
            onViewAll = section.sort?.let { sort -> { actions.open(sort.booksList()) } },
        )
        if (section.visibility == HomeVisibility.LOADING) {
            LoadingCards(layout)
        } else {
            if (section.error != null) RefreshFailedLine(layout, actions.retry)
            Cards(section, layout, onOpen = actions.open)
        }
    }
}

/** On a phone the row runs off the edge of the window; from medium up it fits between the edges. */
@Composable
private fun Cards(
    section: HomeSection,
    layout: HomeLayout,
    onOpen: (Destination) -> Unit,
) {
    LazyRow(
        modifier = Modifier.fillMaxWidth().rowEdges(layout),
        contentPadding = rowPadding(layout),
        horizontalArrangement = Arrangement.spacedBy(layout.cardGap),
    ) {
        items(section.books) { book ->
            BookGridCard(
                book = book.summary(),
                onClick = { onOpen(Destination.BookDetails(book.bookId)) },
                modifier = Modifier.width(layout.cardWidth),
            )
        }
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
    if (layout.compact) this else padding(horizontal = layout.edge)

private fun rowPadding(layout: HomeLayout): PaddingValues =
    if (layout.compact) PaddingValues(horizontal = layout.edge) else PaddingValues()
