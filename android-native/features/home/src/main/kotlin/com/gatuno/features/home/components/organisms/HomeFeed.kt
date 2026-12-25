package com.gatuno.features.home.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.HomeVisibility
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.featureapi.TabReselected
import com.gatuno.features.home.HomeActions
import com.gatuno.features.home.HomeContent
import com.gatuno.features.home.HomeLayout

/**
 * The page of the home: the carousel, the book rows and the request call to action in one vertical
 * scroll. A hidden section is not an item, so it leaves no gap (`HOME-C10`). A tap on the current
 * tab goes back to the top (`HOME-C15`).
 */
@Composable
internal fun HomeFeed(
    content: HomeContent,
    layout: HomeLayout,
    actions: HomeActions,
    reselected: TabReselected,
    modifier: Modifier = Modifier,
) {
    val list = rememberLazyListState()
    ScrollToTopOn(reselected, list)
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        state = list,
        contentPadding = PaddingValues(bottom = GatunoSpacing.x2l + bottomInset(layout)),
        // A heading is centred in a 48 dp line, which adds the rest of the 24 dp between blocks.
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
    ) {
        sections(content.state, layout, actions)
        item(key = "requests") {
            RequestCallToAction(
                content,
                actions,
                Modifier.padding(horizontal = layout.edge, vertical = GatunoSpacing.sm),
            )
        }
    }
}

private fun LazyListScope.sections(
    state: HomeState,
    layout: HomeLayout,
    actions: HomeActions,
) {
    if (state.featured.visibility != HomeVisibility.HIDDEN) {
        item(key = "featured") {
            FeaturedCarousel(state.featured, layout, onRead = { actions.open(Destination.BookDetails(it.bookId)) })
        }
    }
    HomeRow.entries.filter { it.of(state).visibility != HomeVisibility.HIDDEN }.forEach { row ->
        item(key = row.name) { BookRow(row, row.of(state), layout, actions) }
    }
}

/** Beside the rail the page reaches the gesture area; over the bottom bar the bar has taken it. */
@Composable
private fun bottomInset(layout: HomeLayout): Dp =
    if (layout.compact) 0.dp else WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()

/** Scrolls [list] to the top when [reselected] changes while the home is shown, not when it opens. */
@Composable
private fun ScrollToTopOn(
    reselected: TabReselected,
    list: LazyListState,
) {
    var seen by remember { mutableIntStateOf(reselected.count) }
    LaunchedEffect(reselected.count) {
        if (reselected.count != seen) {
            seen = reselected.count
            list.animateScrollToItem(0)
        }
    }
}
