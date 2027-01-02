package com.gatuno.features.home.latest

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LatestReadsPhase
import com.gatuno.core.ffi.LatestReadsState
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.designsystem.components.HistoryIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.MessageView
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.window.currentWindowClass
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.LatestReadsRoute
import com.gatuno.featureapi.screen.screenViewModel
import com.gatuno.features.home.R
import com.gatuno.features.home.bottomInset
import com.gatuno.features.home.latest.components.HistoryActions
import com.gatuno.features.home.latest.components.HistoryList
import com.gatuno.features.home.latest.components.HistorySkeleton
import kotlinx.coroutines.awaitCancellation
import java.time.LocalDate
import com.gatuno.designsystem.R as DesignR

/** The reading history of a destination: the ViewModel of its back-stack entry and the page. */
@Composable
internal fun LatestReadsScreen(context: ScreenContext) {
    val viewModel = screenViewModel<LatestReadsRoute, LatestReadsViewModel>(context.core, ::LatestReadsViewModel)
    val state by viewModel.state.collectAsState()
    val actions =
        remember(viewModel, context.navigator) {
            HistoryActions(context.navigator::open, viewModel::older, viewModel::retry)
        }
    TellWhenShown(viewModel)
    LatestReadsPage(state, actions, context.navigator)
}

/** The history is read while the page is on the display, and again each time it comes back. */
@Composable
private fun TellWhenShown(viewModel: LatestReadsViewModel) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    LaunchedEffect(viewModel, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            viewModel.shown()
            try {
                awaitCancellation()
            } finally {
                viewModel.hidden()
            }
        }
    }
}

/** The bar over the history, or over the view that says why there is none. */
@Composable
private fun LatestReadsPage(
    state: LatestReadsState,
    actions: HistoryActions,
    navigator: Navigator,
    modifier: Modifier = Modifier,
) {
    CompositionLocalProvider(LocalContentColor provides MaterialTheme.colorScheme.onBackground) {
        // The bar takes the top inset, and the shell the side of its rail.
        Column(
            modifier
                .fillMaxSize()
                .background(MaterialTheme.colorScheme.background)
                .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.End)),
        ) {
            val back = BackAction(stringResource(DesignR.string.page_back), navigator::back)
            AppTopBar(stringResource(R.string.home_latest_reads_title), back = back)
            Body(state, actions, navigator, Modifier.weight(1f).fillMaxWidth())
        }
    }
}

@Composable
private fun Body(
    state: LatestReadsState,
    actions: HistoryActions,
    navigator: Navigator,
    modifier: Modifier = Modifier,
) {
    when (state.phase) {
        LatestReadsPhase.LOADING -> HistorySkeleton(modifier)
        LatestReadsPhase.SHOWN -> {
            // Read with each state, so that "Today" is the day it is when the page comes back.
            val today = LocalDate.now().toEpochDay()
            HistoryList(state, today, actions, bottomInset(currentWindowClass()), modifier)
        }
        LatestReadsPhase.EMPTY ->
            MessageView(HistoryIcons.Empty, stringResource(R.string.home_latest_reads_empty), modifier) {
                AppButton(
                    ButtonLabel(stringResource(R.string.home_latest_reads_explore)),
                    onClick = { navigator.open(Destination.Browse(LaunchIntent(focus = null, sort = null))) },
                )
            }
        LatestReadsPhase.FAILED ->
            ErrorView(stringResource(R.string.home_latest_reads_load_failed), actions.retry, modifier)
    }
}
