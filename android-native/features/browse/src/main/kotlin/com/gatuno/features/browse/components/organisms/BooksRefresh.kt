package com.gatuno.features.browse.components.organisms

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Snackbar
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshState
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseState
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.R
import kotlinx.coroutines.delay
import com.gatuno.designsystem.R as DesignR

/** How long a pull waits for the load it asked for to show before its indicator goes away. */
private const val PULL_SETTLES_MS = 300L

/**
 * Pull to refresh around the list (`BOOK-C2`), and the snackbar of a refresh that failed with books
 * on screen (#437). The books stay in both cases.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun BooksRefresh(
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
    list: @Composable () -> Unit,
) {
    val pulled = rememberPulled(state.load)
    val pull = rememberPullToRefreshState()
    val refreshing = pulled.value || state.load is BrowseLoad.Refreshing
    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = {
            pulled.value = true
            onCommand(BooksCommand.Refresh)
        },
        modifier = modifier,
        state = pull,
        indicator = {
            Indicator(pull, refreshing, Modifier.align(Alignment.TopCenter))
        },
    ) {
        list()
        RefreshFailed(state, onCommand, Modifier.align(Alignment.BottomCenter))
    }
}

/**
 * Whether the list was pulled and the load it asked for is not over. With no book the reload is a
 * first load, which the core reports a moment after the pull.
 */
@Composable
private fun rememberPulled(load: BrowseLoad): MutableState<Boolean> {
    val pulled = remember { mutableStateOf(false) }
    val busy = load is BrowseLoad.Refreshing || load is BrowseLoad.Loading
    LaunchedEffect(pulled.value, busy) {
        if (pulled.value && !busy) {
            delay(PULL_SETTLES_MS)
            pulled.value = false
        }
    }
    return pulled
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun Indicator(
    pull: PullToRefreshState,
    refreshing: Boolean,
    modifier: Modifier = Modifier,
) {
    PullToRefreshDefaults.Indicator(
        state = pull,
        isRefreshing = refreshing,
        modifier = modifier,
        containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
        color = MaterialTheme.colorScheme.primary,
    )
}

/** Says once that the refresh failed; the end of the list keeps the retry. */
@Composable
private fun RefreshFailed(
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    val host = remember { SnackbarHostState() }
    val failed = state.load is BrowseLoad.Failed && state.books.isNotEmpty()
    // Saved, so that a rotation does not say it again.
    var told by rememberSaveable { mutableStateOf(false) }
    val message = stringResource(R.string.browse_books_load_failed)
    val retry = stringResource(DesignR.string.error_retry)
    val command by rememberUpdatedState(onCommand)
    LaunchedEffect(failed) {
        val news = failed && !told
        told = failed
        if (news &&
            host.showSnackbar(message, retry, duration = SnackbarDuration.Long) == SnackbarResult.ActionPerformed
        ) {
            command(BooksCommand.Retry)
        }
    }
    SnackbarHost(host, modifier) { data ->
        Snackbar(
            snackbarData = data,
            containerColor = MaterialTheme.colorScheme.surfaceContainerHighest,
            contentColor = MaterialTheme.colorScheme.onSurface,
            actionColor = MaterialTheme.colorScheme.primary,
        )
    }
}
