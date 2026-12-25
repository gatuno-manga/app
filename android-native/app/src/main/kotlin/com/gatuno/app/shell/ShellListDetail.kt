package com.gatuno.app.shell

import androidx.activity.compose.LocalOnBackPressedDispatcherOwner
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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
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
 * The arrow asks for back as the gesture does, so a page that holds the way out (`HoldPage`), such as
 * the backup codes nobody saved yet (#412), holds the arrow too.
 *
 * When a row of the list is tapped, focus moves into the detail pane, so a screen reader and the
 * keyboard follow the page that opened.
 */
@Composable
internal fun ListDetailPanes(
    shell: ShellController,
    shown: ShownDetail,
    list: @Composable () -> Unit,
    detail: @Composable () -> Unit,
) {
    val requester = rememberDetailFocus(shell, shown.entryId)
    Column(Modifier.fillMaxSize()) {
        AppTopBar(
            title = stringResource(R.string.app_shell_settings_title),
            back = BackAction(stringResource(R.string.app_shell_back), systemBack(shell::back)),
        )
        Row(Modifier.fillMaxSize()) {
            Box(
                Modifier
                    .width(GatunoSizes.paneList)
                    .fillMaxHeight()
                    .semantics { isTraversalGroup = true }
                    .testTag(LIST_PANE_TAG),
            ) { list() }
            DetailPane(requester, pageTitle(shown.page), detail)
        }
    }
}

/** Back through the dispatcher of the Activity, where a page can hold it; [fallback] where there is none. */
@Composable
private fun systemBack(fallback: () -> Unit): () -> Unit {
    val dispatcher = LocalOnBackPressedDispatcherOwner.current?.onBackPressedDispatcher
    return { dispatcher?.onBackPressed() ?: fallback() }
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

/** What the detail pane shows: [page], or nothing yet, for the settings entry [entryId]. */
@Immutable
internal class ShownDetail(
    val entryId: String,
    val page: Destination?,
)

/** What a screen reader calls the detail pane while it shows [page]. */
@Composable
@Suppress("CyclomaticComplexMethod") // one case per variant: the table is the point
private fun pageTitle(page: Destination?): String =
    stringResource(
        when (page) {
            Destination.Profile -> R.string.app_shell_page_profile
            Destination.Appearance -> R.string.app_shell_page_appearance
            Destination.Reading -> R.string.app_shell_page_reading
            Destination.DownloadRules -> R.string.app_shell_page_downloads
            Destination.AppLock -> R.string.app_shell_page_app_lock
            Destination.MfaSettings -> R.string.app_shell_page_mfa
            Destination.Certificates -> R.string.app_shell_page_certificates
            Destination.About -> R.string.app_shell_page_about
            // No `else`: a new page of the settings does not build until it has its title here.
            Destination.Home, Destination.Library, is Destination.Browse, is Destination.BookDetails,
            is Destination.Reader, is Destination.SignIn, is Destination.SignUp, is Destination.MfaChallenge,
            Destination.SettingsHub, Destination.RequestsList, Destination.RequestForm, Destination.Welcome,
            Destination.Failure, null,
            -> R.string.app_shell_detail_pane
        },
    )

/**
 * The requester of the detail pane of [entryId]. It takes the focus once for each row tapped in that
 * list, and for nothing else: not for a first composition, a change of width or the preview of a
 * back gesture.
 */
@Composable
private fun rememberDetailFocus(
    shell: ShellController,
    entryId: String,
): FocusRequester {
    val requester = remember { FocusRequester() }
    val asked = shell.focusDetailOf == entryId
    LaunchedEffect(asked) {
        if (asked) {
            shell.focusDetailOf = null
            requester.requestFocus()
        }
    }
    return requester
}

/** Test tags of the two panes. */
internal const val LIST_PANE_TAG = "shell-pane-list"
internal const val DETAIL_PANE_TAG = "shell-pane-detail"
