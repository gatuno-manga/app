package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.BoxScope
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshState
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import kotlinx.coroutines.delay

/** How long a pull waits for the load it asked for to show before its indicator goes away. */
private const val PULL_SETTLES_MS = 300L

/** What the list under a [PullToRefresh] does now. */
enum class RefreshPhase {
    Idle,

    /** It loads with nothing to show, which the list says itself unless it was pulled. */
    Loading,

    /** It loads again over what it shows. */
    Refreshing,
}

/** Pull to refresh around a list that scrolls. What the list shows stays until the answer. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun PullToRefresh(
    phase: RefreshPhase,
    onRefresh: () -> Unit,
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    val pulled = rememberPulled(phase)
    val pull = rememberPullToRefreshState()
    val refreshing = pulled.value || phase == RefreshPhase.Refreshing
    PullToRefreshBox(
        isRefreshing = refreshing,
        onRefresh = {
            pulled.value = true
            onRefresh()
        },
        modifier = modifier,
        state = pull,
        indicator = { Indicator(pull, refreshing, Modifier.align(Alignment.TopCenter)) },
        content = content,
    )
}

/**
 * Whether the list was pulled and the load it asked for is not over. With nothing to show the reload
 * is a first load, which the core reports a moment after the pull.
 */
@Composable
private fun rememberPulled(phase: RefreshPhase): MutableState<Boolean> {
    val pulled = remember { mutableStateOf(false) }
    val busy = phase != RefreshPhase.Idle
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
