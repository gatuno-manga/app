package com.gatuno.features.home

import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.HomeStatus
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.designsystem.book.PressedBook
import com.gatuno.designsystem.components.atoms.ProfileAction
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.designsystem.components.organisms.AppLogoBar
import com.gatuno.designsystem.components.organisms.BookActionsHost
import com.gatuno.designsystem.error.throttledMessageRes
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.home.components.organisms.HomeEmpty
import com.gatuno.features.home.components.organisms.HomeFeed

/** The home of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
fun HomeScreen(context: ScreenContext) {
    val viewModel = screenViewModel<HomeRoute, HomeViewModel>(context.core, ::HomeViewModel)
    val state by viewModel.state.collectAsState()
    val profile by viewModel.profile.collectAsState()
    val connection by viewModel.connection.collectAsState()
    val actions = rememberHomeActions(context.navigator, viewModel)
    BookActionsHost(viewModel.bookActions, onOpen = { actions.open(Destination.BookDetails(it)) }) {
        HomePage(HomeContent(state, profile, connection), actions, context.tabReselected)
    }
}

/** What the home draws. [profile] and [connection] are null until their first value arrives. */
@Immutable
internal data class HomeContent(
    val state: HomeState,
    val profile: ProfileSummary?,
    val connection: Connection?,
)

/** What a tap does: opens a destination (the app crate decides what shows), retries, or opens the quick actions. */
@Immutable
internal class HomeActions(
    val open: (Destination) -> Unit,
    val retry: () -> Unit,
    val showActions: (PressedBook) -> Unit,
)

/** The actions of the screen, the same object until the host or the ViewModel changes. */
@Composable
private fun rememberHomeActions(
    navigator: Navigator,
    viewModel: HomeViewModel,
): HomeActions =
    remember(navigator, viewModel) {
        HomeActions(navigator::open, viewModel::retry, viewModel.bookActions::show)
    }

/** The top bar (`HOME-C1`) over the page, over plain data. */
@Composable
private fun HomePage(
    content: HomeContent,
    actions: HomeActions,
    reselected: TabReselected,
    modifier: Modifier = Modifier,
) {
    // The background of the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(modifier = modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(Modifier.windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End))) {
            AppLogoBar { ProfileAction(content.profile, onClick = { actions.open(Destination.SettingsHub) }) }
            HomeBody(content, actions, reselected, Modifier.weight(1f))
        }
    }
}

/** The page the state asks for: the sections, or one view that says why there are none. */
@Composable
private fun HomeBody(
    content: HomeContent,
    actions: HomeActions,
    reselected: TabReselected,
    modifier: Modifier = Modifier,
) {
    val window = currentWindowClass()
    val message = modifier.padding(bottom = bottomInset(window))
    when (val status = content.state.status) {
        HomeStatus.Loading, HomeStatus.Ready ->
            BoxWithConstraints(modifier) {
                HomeFeed(content, HomeLayout(window, maxWidth), actions, reselected)
            }
        HomeStatus.Empty -> HomeEmpty(content, window, actions, message)
        HomeStatus.OfflineNothingSaved -> OfflineEmptyView(actions.retry, message, content.state.pageRetry())
        is HomeStatus.Failed ->
            ErrorView(
                message = stringResource(throttledMessageRes(status.code) ?: R.string.home_home_load_failed),
                onRetry = actions.retry,
                modifier = message,
                retry = content.state.pageRetry(),
            )
    }
}
