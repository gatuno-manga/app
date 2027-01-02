package com.gatuno.features.bookrequests.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.designsystem.components.molecules.LoadMoreFooter
import com.gatuno.designsystem.components.molecules.LoadMoreState
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.features.bookrequests.ListActions
import com.gatuno.features.bookrequests.ListContent
import com.gatuno.features.bookrequests.components.molecules.RequestCard
import com.gatuno.features.bookrequests.components.molecules.RequestCardSkeleton
import com.gatuno.features.bookrequests.moreFailedRes
import com.gatuno.features.bookrequests.pagesOnScroll
import com.gatuno.features.bookrequests.refreshFailedRes
import kotlinx.coroutines.flow.first
import com.gatuno.designsystem.R as DesignR

private const val SKELETONS = 4

/** How many cards before the last one the next page is asked for (`REQ-C1`). */
private const val CARDS_AHEAD = 3

/**
 * The requests, the newest first, with the failure of a reload over them and the next page under them.
 * The cards have no key: with one, the list would stay on the card that was first and hide a new one.
 */
@Composable
internal fun RequestsList(
    content: ListContent,
    actions: ListActions,
    modifier: Modifier = Modifier,
) {
    val requests = content.state.requests
    LoadMoreNearTheEnd(content, actions.loadMore)
    Column(modifier.fillMaxSize()) {
        RefreshFailed(content.state.load, actions.retry)
        RequestColumn(content.list, Modifier.weight(1f)) {
            items(requests) { RequestCard(it, { actions.openUrl(it.url) }, CardWidth) }
            item { MoreRequests(content.state.load, actions.retry) }
        }
    }
}

/** The places of the cards of the first load, said as one "Loading". */
@Composable
internal fun RequestSkeletons(modifier: Modifier = Modifier) {
    val loading = stringResource(DesignR.string.common_loading)
    RequestColumn(rememberLazyListState(), modifier.clearAndSetSemantics { contentDescription = loading }) {
        items(SKELETONS) { RequestCardSkeleton(CardWidth) }
    }
}

private val CardWidth = Modifier.widthIn(max = GatunoSizes.paneDetailMax)

/** One column of cards, as wide as the page up to 720 dp. */
@Composable
private fun RequestColumn(
    list: LazyListState,
    modifier: Modifier = Modifier,
    cards: LazyListScope.() -> Unit,
) {
    LazyColumn(
        modifier = modifier.fillMaxSize(),
        state = list,
        contentPadding = PaddingValues(currentWindowClass().edge, GatunoSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        horizontalAlignment = Alignment.CenterHorizontally,
        content = cards,
    )
}

/** Over the list and not in it, so that it is seen wherever the list is scrolled to. */
@Composable
private fun RefreshFailed(
    load: BookRequestLoad,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (load is BookRequestLoad.Failed) {
        LoadMoreFooter(LoadMoreState.Failed(stringResource(load.failure.refreshFailedRes()), onRetry), modifier)
    }
}

@Composable
private fun MoreRequests(
    load: BookRequestLoad,
    onRetry: () -> Unit,
    modifier: Modifier = Modifier,
) {
    when (load) {
        is BookRequestLoad.LoadingMore -> LoadMoreFooter(LoadMoreState.Loading, modifier)
        is BookRequestLoad.MoreFailed ->
            LoadMoreFooter(LoadMoreState.Failed(stringResource(load.failure.moreFailedRes()), onRetry), modifier)
        else -> Unit
    }
}

/**
 * Asks for the next page while the end is near. It reads the layout and waits for no scroll, so a page
 * shorter than the screen goes on by itself.
 */
@Composable
private fun LoadMoreNearTheEnd(
    content: ListContent,
    onLoadMore: () -> Unit,
) {
    val load by rememberUpdatedState(onLoadMore)
    val last = content.state.requests.lastIndex
    val pages = pagesOnScroll(content.state.load)
    LaunchedEffect(content.list, last, pages) {
        if (!pages) return@LaunchedEffect
        snapshotFlow { content.list.lastShown() >= last - CARDS_AHEAD }.first { it }
        load()
    }
}

/** The last item on the screen; before the first layout there is none. */
private fun LazyListState.lastShown(): Int = layoutInfo.visibleItemsInfo.lastOrNull()?.index ?: -1
