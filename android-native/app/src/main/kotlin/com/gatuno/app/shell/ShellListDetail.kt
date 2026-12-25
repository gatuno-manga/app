package com.gatuno.app.shell

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.navigation.NavGraphBuilder
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.rememberNavController
import com.gatuno.app.R
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.TabReselected
import com.gatuno.featureapi.route.DestinationCodec

/**
 * List-detail (`SET-C16`, #594): the list pane is [GatunoSizes.paneList] wide, the detail pane at
 * most [GatunoSizes.paneDetailMax], each scrolls on its own, and one top bar spans both. The
 * layout is a rendering mode: the caller passes what the stack already holds.
 *
 * Whenever [detailKey] changes while the panes stay, focus moves into the detail pane, so a
 * screen reader and the keyboard follow the page that opened; a first composition does not take
 * focus, so crossing 840 dp never moves it.
 */
@Composable
internal fun ListDetailPanes(
    shell: ShellController,
    detailKey: Destination?,
    list: @Composable () -> Unit,
    detail: @Composable () -> Unit,
) {
    val requester = rememberDetailFocus(shell, detailKey)
    Column(Modifier.fillMaxSize()) {
        AppTopBar(
            title = stringResource(R.string.app_shell_settings_title),
            back = BackAction(stringResource(R.string.app_shell_back), shell::back),
        )
        Row(Modifier.fillMaxSize()) {
            Box(Modifier.width(GatunoSizes.paneList).fillMaxHeight().testTag(LIST_PANE_TAG)) { list() }
            DetailPane(requester, detail)
        }
    }
}

@Composable
private fun RowScope.DetailPane(
    requester: FocusRequester,
    detail: @Composable () -> Unit,
) {
    val title = stringResource(R.string.app_shell_detail_pane)
    Box(
        Modifier
            .weight(1f)
            .fillMaxHeight()
            .semantics { paneTitle = title },
    ) {
        Box(
            Modifier
                .widthIn(max = GatunoSizes.paneDetailMax)
                .fillMaxHeight()
                .testTag(DETAIL_PANE_TAG)
                .focusRequester(requester)
                .focusable(),
        ) { detail() }
    }
}

/** The requester of the detail pane, which takes focus when [detailKey] changes under the same panes. */
@Composable
private fun rememberDetailFocus(
    shell: ShellController,
    detailKey: Destination?,
): FocusRequester {
    val requester = remember { FocusRequester() }
    LaunchedEffect(detailKey) {
        val before = shell.paneDetail
        shell.paneDetail = detailKey
        if (before != null && before != detailKey) requester.requestFocus()
    }
    DisposableEffect(shell) { onDispose { if (shell.paneDetail == detailKey) shell.paneDetail = null } }
    return requester
}

/**
 * A screen of its own back-stack entry, for a pane no entry of the shell's stacks backs: the list
 * beside a sub-page, and the default detail beside the list. A single-entry host gives the screen
 * its own ViewModel and saved state, as an entry of a stack does, and no back callback.
 */
@Composable
internal fun PaneScreen(
    deps: ShellDeps,
    shell: ShellController,
    destination: Destination,
    pane: PanePlacement,
) {
    val current by rememberUpdatedState(pane)
    key(destination) {
        val controller = rememberNavController()
        val graph: NavGraphBuilder.() -> Unit =
            remember(destination) {
                {
                    screens { _, _ ->
                        deps.registry
                            .screen(destination)
                            ?.invoke(ScreenContext(deps.core, TabReselected.None, shell, current))
                    }
                }
            }
        NavHost(controller, DestinationCodec.toRoute(destination), Modifier.fillMaxSize(), builder = graph)
    }
}

/** Test tags of the two panes. */
internal const val LIST_PANE_TAG = "shell-pane-list"
internal const val DETAIL_PANE_TAG = "shell-pane-detail"
