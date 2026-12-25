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
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import com.gatuno.app.R
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.theme.GatunoSizes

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
            Box(
                Modifier
                    .width(GatunoSizes.paneList)
                    .fillMaxHeight()
                    .semantics { isTraversalGroup = true }
                    .testTag(LIST_PANE_TAG),
            ) { list() }
            DetailPane(requester, pageTitle(detailKey), detail)
        }
    }
}

/**
 * The detail pane. It carries the name of the page twice: as the title of the pane, which a screen
 * reader announces when the page changes, and as the name of the node that takes the focus, which
 * would be silent without one. Its children stay nodes of their own.
 */
@Composable
private fun RowScope.DetailPane(
    requester: FocusRequester,
    title: String,
    detail: @Composable () -> Unit,
) {
    Box(
        Modifier
            .weight(1f)
            .fillMaxHeight()
            .semantics {
                paneTitle = title
                isTraversalGroup = true
            },
    ) {
        Box(
            Modifier
                .widthIn(max = GatunoSizes.paneDetailMax)
                .fillMaxHeight()
                .testTag(DETAIL_PANE_TAG)
                .semantics { contentDescription = title }
                .focusRequester(requester)
                .focusable(),
        ) { detail() }
    }
}

/** What a screen reader calls the detail pane while it shows [page]. */
@Composable
private fun pageTitle(page: Destination?): String =
    stringResource(
        when (page) {
            Destination.Profile -> R.string.app_shell_page_profile
            Destination.DownloadRules -> R.string.app_shell_page_downloads
            Destination.AppLock -> R.string.app_shell_page_app_lock
            Destination.MfaSettings -> R.string.app_shell_page_mfa
            Destination.Certificates -> R.string.app_shell_page_certificates
            else -> R.string.app_shell_detail_pane
        },
    )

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
    val last by rememberUpdatedState(detailKey)
    DisposableEffect(shell) { onDispose { if (shell.paneDetail == last) shell.paneDetail = null } }
    return requester
}

/** Test tags of the two panes. */
internal const val LIST_PANE_TAG = "shell-pane-list"
internal const val DETAIL_PANE_TAG = "shell-pane-detail"
