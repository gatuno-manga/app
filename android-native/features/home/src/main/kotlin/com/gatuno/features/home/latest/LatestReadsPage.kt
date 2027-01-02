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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableLongStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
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

/** The day it is by the device, in days since 1970-01-01. */
private fun deviceDay(): Long = LocalDate.now().toEpochDay()

/** What the page draws: the state of the history and the day it is, for "Today" and "Yesterday". */
@Immutable
internal data class LatestContent(
    val state: LatestReadsState,
    val today: Long,
)

/**
 * The reading history of a destination: the ViewModel of its back-stack entry and the page. [clock]
 * says the day it is.
 */
@Composable
internal fun LatestReadsScreen(
    context: ScreenContext,
    clock: () -> Long = ::deviceDay,
) {
    val viewModel = screenViewModel<LatestReadsRoute, LatestReadsViewModel>(context.core, ::LatestReadsViewModel)
    val state by viewModel.state.collectAsState()
    val actions =
        remember(viewModel, context.navigator) {
            HistoryActions(context.navigator::open, viewModel::older, viewModel::retry)
        }
    var today by remember { mutableLongStateOf(clock()) }
    // The day is taken on each start: after midnight the same data comes back, which alone would
    // draw nothing again.
    TellWhenShown(viewModel) { today = clock() }
    LatestReadsPage(LatestContent(state, today), actions, context.navigator)
}

/** The history is read while the page is on the display, and again each time it comes back. */
@Composable
private fun TellWhenShown(
    viewModel: LatestReadsViewModel,
    onStart: () -> Unit,
) {
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    val started by rememberUpdatedState(onStart)
    LaunchedEffect(viewModel, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.STARTED) {
            started()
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
    content: LatestContent,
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
            Body(content, actions, navigator, Modifier.weight(1f).fillMaxWidth())
        }
    }
}

@Composable
private fun Body(
    content: LatestContent,
    actions: HistoryActions,
    navigator: Navigator,
    modifier: Modifier = Modifier,
) {
    when (content.state.phase) {
        LatestReadsPhase.LOADING -> HistorySkeleton(modifier)
        LatestReadsPhase.SHOWN ->
            HistoryList(content.state, content.today, actions, bottomInset(currentWindowClass()), modifier)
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
