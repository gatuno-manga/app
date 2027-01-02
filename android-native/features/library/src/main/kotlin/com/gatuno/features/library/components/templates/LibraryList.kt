package com.gatuno.features.library.components.templates

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.featureapi.TabReselected
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryShown
import com.gatuno.features.library.components.organisms.AttentionPane
import com.gatuno.features.library.components.organisms.NowPane
import com.gatuno.features.library.components.organisms.SpacePane
import com.gatuno.features.library.components.organisms.books

/** The gesture area under the page; on a phone the bottom bar of the shell takes it. */
@Composable
internal fun bottomInset(window: WindowClass): Dp =
    if (window == WindowClass.Compact) {
        0.dp
    } else {
        WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    }

/** What the list is laid out by. */
@Immutable
internal data class LibraryLayout(
    val window: WindowClass,
    val frame: LibraryFrame,
)

/** The cards over the books in one list, or beside them on a wide window, each with a scroll of its own. */
@Composable
internal fun LibraryList(
    shown: LibraryShown,
    layout: LibraryLayout,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val list = rememberLazyListState()
    ScrollToTopOn(layout.frame.reselected, list)
    if (layout.window == WindowClass.Expanded) {
        val apart = Arrangement.spacedBy(GatunoSpacing.x2l)
        Row(modifier.fillMaxSize().padding(horizontal = layout.window.edge), apart) {
            CardsPane(shown, layout, actions)
            LazyColumn(Modifier.weight(1f), list, PaddingValues(bottom = layout.bottom())) {
                books(shown, layout.frame.sort, actions)
            }
        }
    } else {
        OneList(shown, layout, actions, modifier, list)
    }
}

@Composable
private fun LibraryLayout.bottom(): Dp = GatunoSpacing.x2l + bottomInset(window)

@Composable
private fun CardsPane(
    shown: LibraryShown,
    layout: LibraryLayout,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .width(GatunoSizes.paneList)
                .verticalScroll(rememberScrollState())
                .padding(top = GatunoSpacing.md, bottom = layout.bottom()),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
    ) {
        SpacePane(shown)
        NowPane(shown, actions)
        AttentionPane(shown, actions)
    }
}

/** A card that comes or goes is an item of its own, so the row on top stays where it is. */
@Composable
private fun OneList(
    shown: LibraryShown,
    layout: LibraryLayout,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
    list: LazyListState = rememberLazyListState(),
) {
    val edge = layout.window.edge
    val padding = PaddingValues(start = edge, top = GatunoSpacing.sm, end = edge, bottom = layout.bottom())
    LazyColumn(modifier.fillMaxSize(), list, padding) {
        val apart = Modifier.padding(bottom = GatunoSpacing.x2l)
        item(key = "space", contentType = "space") { SpacePane(shown, apart) }
        if (shown.hasNow) item(key = "now", contentType = "now") { NowPane(shown, actions, apart) }
        if (shown.hasAttention) {
            item(key = "attention", contentType = "attention") { AttentionPane(shown, actions, apart) }
        }
        books(shown, layout.frame.sort, actions)
    }
}

/** Scrolls [list] to the top when the current tab is tapped again, not when the page opens. */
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
