package com.gatuno.features.browse.components.organisms

import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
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
import com.gatuno.designsystem.components.molecules.AppSnackbarHost
import com.gatuno.designsystem.components.organisms.PullToRefresh
import com.gatuno.designsystem.components.organisms.RefreshPhase
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.R
import com.gatuno.features.browse.failureReason
import com.gatuno.designsystem.R as DesignR

/**
 * Pull to refresh around the list (`BOOK-C2`), and the snackbar of a refresh that failed with books
 * on screen (#437). The books stay in both cases.
 */
@Composable
internal fun BooksRefresh(
    state: BrowseState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
    list: @Composable () -> Unit,
) {
    val phase =
        when (state.load) {
            is BrowseLoad.Refreshing -> RefreshPhase.Refreshing
            is BrowseLoad.Loading -> RefreshPhase.Loading
            else -> RefreshPhase.Idle
        }
    PullToRefresh(phase, onRefresh = { onCommand(BooksCommand.Refresh) }, modifier) {
        list()
        RefreshFailed(state, onCommand, Modifier.align(Alignment.BottomCenter))
    }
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
    val message = stringResource(state.failureReason() ?: R.string.browse_books_load_failed)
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
    AppSnackbarHost(host, modifier)
}
