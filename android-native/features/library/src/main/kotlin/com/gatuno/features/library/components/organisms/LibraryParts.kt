package com.gatuno.features.library.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryOverlay
import com.gatuno.features.library.LibraryShown
import com.gatuno.features.library.R
import com.gatuno.features.library.components.molecules.AttentionCard
import com.gatuno.features.library.components.molecules.BookDownloadsRow
import com.gatuno.features.library.components.molecules.ListHeader
import com.gatuno.features.library.components.molecules.NowCard
import com.gatuno.features.library.components.molecules.PartTitle
import com.gatuno.features.library.components.molecules.SpaceCard

/** The space the downloads take. */
@Composable
internal fun SpacePane(
    shown: LibraryShown,
    modifier: Modifier = Modifier,
) {
    shown.space?.let { SpaceCard(it, modifier) }
}

/** What runs, under its name. */
@Composable
internal fun NowPane(
    shown: LibraryShown,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val line = shown.now ?: return
    Part(stringResource(R.string.library_now), modifier) { NowCard(line, actions) }
}

/** What failed, under its name. */
@Composable
internal fun AttentionPane(
    shown: LibraryShown,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val line = shown.attention ?: return
    Part(stringResource(R.string.library_attention), modifier) { AttentionCard(line, actions) }
}

@Composable
private fun Part(
    name: String,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Column(modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        PartTitle(name)
        content()
    }
}

/** The header of the books and a row for each. */
internal fun LazyListScope.books(
    shown: LibraryShown,
    sort: DownloadsSort,
    actions: LibraryActions,
) {
    item(key = "header", contentType = "header") {
        ListHeader(shown.books.size, sort, onSort = { actions.overlay(LibraryOverlay.Sorts) })
    }
    items(shown.books, key = { it.book.bookId.value }, contentType = { "book" }) { BookDownloadsRow(it, actions) }
}
