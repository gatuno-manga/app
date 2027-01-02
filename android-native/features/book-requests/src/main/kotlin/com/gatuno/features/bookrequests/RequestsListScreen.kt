package com.gatuno.features.bookrequests

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.withResumed
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ids.LinkTarget
import com.gatuno.designsystem.components.ActionIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.molecules.OfflineBannerMessage
import com.gatuno.designsystem.components.organisms.PullToRefresh
import com.gatuno.designsystem.components.organisms.RefreshPhase
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.bookrequests.components.organisms.NoRequests
import com.gatuno.features.bookrequests.components.organisms.RequestForm
import com.gatuno.features.bookrequests.components.organisms.RequestSkeletons
import com.gatuno.features.bookrequests.components.organisms.RequestsList
import com.gatuno.features.bookrequests.components.templates.RequestsBar
import com.gatuno.features.bookrequests.components.templates.RequestsPage
import kotlinx.coroutines.flow.filter
import kotlinx.coroutines.launch

/** What a tap or a scroll of the list page does. */
@Immutable
internal data class ListActions(
    val create: () -> Unit,
    val openUrl: (LinkTarget) -> Unit,
    val loadMore: () -> Unit,
    val refresh: () -> Unit,
    val retry: () -> Unit,
    val restart: () -> Unit = {},
)

/** The requests list of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
internal fun RequestsListScreen(
    context: ScreenContext,
    sent: RequestSent,
) {
    val viewModel = screenViewModel<RequestsListRoute, RequestsListViewModel>(context.core, ::RequestsListViewModel)
    val state by viewModel.state.collectAsState()
    val app = LocalContext.current
    val actions =
        remember(viewModel, context.navigator, app) {
            ListActions(
                create = { context.navigator.open(Destination.RequestForm) },
                openUrl = app::openAddress,
                loadMore = viewModel::loadMore,
                refresh = viewModel::refresh,
                retry = viewModel::retry,
                restart = { context.relaunch.relaunch(Relaunch.SAME_PLACE) },
            )
        }
    val list = rememberLazyListState()
    val notices = remember { SnackbarHostState() }
    SayWhenSent(sent, list, notices)
    OfflineBannerMessage(R.string.book_requests_offline_banner)
    RequestsListPage(ListContent(state, list, notices), actions, context.navigator::back)
}

/** What the list page draws: [list] is where it is scrolled to, and [notices] what shows over it. */
@Immutable
internal class ListContent(
    val state: BookRequestListState,
    val list: LazyListState,
    val notices: SnackbarHostState,
)

/** The bar with its add action over the requests, or over the view that says why there are none. */
@Composable
private fun RequestsListPage(
    content: ListContent,
    actions: ListActions,
    back: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val add = stringResource(R.string.book_requests_create_title)
    RequestsPage(
        bar = RequestsBar(stringResource(R.string.book_requests_title), back),
        notices = content.notices,
        modifier = modifier,
        actions = { AppIconButton(ActionIcons.Add, add, actions.create) },
    ) {
        PullToRefresh(content.state.load.phase, actions.refresh, Modifier.fillMaxSize()) {
            when (val body = bodyOf(content.state)) {
                RequestsBody.Loading -> RequestSkeletons()
                RequestsBody.Listed -> RequestsList(content, actions)
                else -> NoRequests(body, actions)
            }
        }
    }
}

private val BookRequestLoad.phase: RefreshPhase
    get() =
        when (this) {
            is BookRequestLoad.Loading -> RefreshPhase.Loading
            is BookRequestLoad.Refreshing -> RefreshPhase.Refreshing
            else -> RefreshPhase.Idle
        }

/** Says that a request was sent once the form is left for this list, which has it on top (`REQ-C7`). */
@Composable
private fun SayWhenSent(
    sent: RequestSent,
    list: LazyListState,
    notices: SnackbarHostState,
) {
    val message = stringResource(R.string.book_requests_success)
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(sent, lifecycle, message) {
        snapshotFlow { sent.isNews }.filter { it }.collect {
            lifecycle.withResumed { sent.told() }
            list.requestScrollToItem(0)
            launch { notices.showSnackbar(message) }
        }
    }
}
