package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.isTraversalGroup
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsSelection
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.organisms.AppTopBar
import com.gatuno.designsystem.components.organisms.BackAction
import com.gatuno.designsystem.components.organisms.sheetColor
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.BookDetailsCommand
import com.gatuno.features.bookdetails.BookOverlay
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.SelectionActionButton
import com.gatuno.features.bookdetails.components.atoms.SelectionActionLook

/** The top bar of the selection, over what [downloads] counts now. It alone is drawn again for it. */
@Composable
internal fun SelectionBar(
    downloads: DownloadsShown,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val chapters by remember(downloads) {
        derivedStateOf {
            downloads.book.selection
                ?.chapters
                ?.toInt() ?: 0
        }
    }
    SelectionTopBar(
        chapters = chapters,
        onClose = { actions.send(BookDetailsCommand.LeaveSelection) },
        onSelectAll = { actions.send(BookDetailsCommand.SelectAll) },
        modifier = modifier,
    )
}

/** The actions on the chapters picked. A delete of more than one asks first (`BOOK-C17`). */
@Composable
internal fun SelectionBottomBar(
    downloads: DownloadsShown,
    actions: BookDetailsActions,
    modifier: Modifier = Modifier,
) {
    val selection by remember(downloads) { derivedStateOf { downloads.book.selection } }
    val shown = selection ?: return
    SelectionActions(shown, modifier = modifier, onAction = { action ->
        val deletes = shown.removal?.chapters ?: 0u
        if (action == BookDetailsAction.DELETE && deletes > 1u) {
            actions.overlay(BookOverlay.DeleteSelection)
        } else {
            actions.send(BookDetailsCommand.OnSelection(action))
        }
    })
}

/** `App/Organism/Capítulos/Barra de seleção`: leaves the selection, counts it and picks every loaded chapter. */
@Composable
private fun SelectionTopBar(
    chapters: Int,
    onClose: () -> Unit,
    onSelectAll: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val title =
        if (chapters == 0) {
            stringResource(R.string.book_details_books_selection_count_none)
        } else {
            pluralStringResource(R.plurals.book_details_books_selection_count, chapters, chapters)
        }
    Column(modifier) {
        AppTopBar(
            title = title,
            back =
                BackAction(stringResource(R.string.book_details_books_selection_close), ShellIcons.Close, onClose),
        ) {
            AppIconButton(
                ChapterIcons.Completed,
                stringResource(R.string.book_details_books_selection_select_loaded),
                onSelectAll,
            )
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    }
}

/**
 * `App/Organism/Capítulos/Ações da seleção`: Download and Delete, off when they fit no picked chapter, and
 * Pause, Resume and Retry when they fit one. It lies on the gesture area.
 */
@Composable
private fun SelectionActions(
    selection: BookDetailsSelection,
    onAction: (BookDetailsAction) -> Unit,
    modifier: Modifier = Modifier,
) {
    // A panel over the page, not a control: there is no atom for a surface.
    @Suppress("atoms-location/warning")
    Surface(
        modifier = modifier.fillMaxWidth().semantics { isTraversalGroup = true },
        color = sheetColor(),
        contentColor = MaterialTheme.colorScheme.onSurface,
    ) {
        Column {
            HorizontalDivider(color = MaterialTheme.colorScheme.outline)
            val gestures = WindowInsets.navigationBars.only(WindowInsetsSides.Bottom)
            FlowRow(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .windowInsetsPadding(gestures)
                        .padding(horizontal = GatunoSpacing.sm, vertical = GatunoSpacing.xs),
                horizontalArrangement = Arrangement.SpaceEvenly,
            ) {
                Choices(selection, onAction)
            }
        }
    }
}

@Composable
private fun FlowRowScope.Choices(
    selection: BookDetailsSelection,
    onAction: (BookDetailsAction) -> Unit,
) {
    Choice(BookDetailsAction.DOWNLOAD, selection.toDownload > 0u, onAction)
    if (selection.toPause > 0u) Choice(BookDetailsAction.PAUSE, enabled = true, onAction)
    if (selection.toResume > 0u) Choice(BookDetailsAction.RESUME, enabled = true, onAction)
    if (selection.toRetry > 0u) Choice(BookDetailsAction.RETRY, enabled = true, onAction)
    Choice(BookDetailsAction.DELETE, selection.removal != null, onAction)
}

@Composable
private fun Choice(
    action: BookDetailsAction,
    enabled: Boolean,
    onAction: (BookDetailsAction) -> Unit,
) = SelectionActionButton(action.look(), enabled, { onAction(action) })

@Composable
private fun BookDetailsAction.look(): SelectionActionLook =
    when (this) {
        BookDetailsAction.DOWNLOAD ->
            SelectionActionLook(DownloadIcons.Download, stringResource(R.string.book_details_books_selection_download))
        BookDetailsAction.PAUSE ->
            SelectionActionLook(DownloadActionIcons.Pause, stringResource(R.string.book_details_books_selection_pause))
        BookDetailsAction.RESUME ->
            SelectionActionLook(
                DownloadActionIcons.Resume,
                stringResource(R.string.book_details_books_selection_resume),
            )
        BookDetailsAction.RETRY ->
            SelectionActionLook(DownloadActionIcons.Retry, stringResource(R.string.book_details_books_selection_retry))
        BookDetailsAction.DELETE ->
            SelectionActionLook(
                DownloadActionIcons.Delete,
                stringResource(R.string.book_details_books_selection_delete),
                deletes = true,
            )
    }
