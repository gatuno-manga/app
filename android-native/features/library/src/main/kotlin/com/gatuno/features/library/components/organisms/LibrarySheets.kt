package com.gatuno.features.library.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsRemoval
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.molecules.AppRadioRow
import com.gatuno.designsystem.components.molecules.book.ActionNote
import com.gatuno.designsystem.components.molecules.book.ActionTone
import com.gatuno.designsystem.components.molecules.book.BookActionRow
import com.gatuno.designsystem.components.organisms.AppBottomSheet
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryCommand
import com.gatuno.features.library.LibraryOverlay
import com.gatuno.features.library.R
import com.gatuno.features.library.booksText
import com.gatuno.features.library.components.atoms.SmallText
import com.gatuno.features.library.countText
import com.gatuno.features.library.failedText
import com.gatuno.features.library.pausedText
import com.gatuno.features.library.text
import com.gatuno.features.library.titleText

/** What a sheet is headed with. */
private class SheetHead(
    val title: String,
    val detail: String? = null,
)

/** A sheet of the page. A choice slides it away first, and then closes it and is made. */
@Composable
private fun LibrarySheet(
    head: SheetHead,
    actions: LibraryActions,
    content: @Composable ColumnScope.(choose: (() -> Unit) -> Unit) -> Unit,
) {
    val onClose = { actions.overlay(null) }
    AppBottomSheet(head.title, onClose) { close ->
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = GatunoSpacing.lg)) {
            Column(
                modifier =
                    Modifier
                        .padding(horizontal = GatunoSpacing.x2l)
                        .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.md),
                verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
            ) {
                Text(head.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
                head.detail?.let { SmallText(it) }
            }
            content { choice ->
                close {
                    onClose()
                    choice()
                }
            }
        }
    }
}

/** The actions on every download: the network they use, and deleting them. */
@Composable
internal fun OptionsSheet(
    removal: DownloadsRemoval,
    actions: LibraryActions,
) {
    LibrarySheet(SheetHead(stringResource(R.string.library_downloads), removal.booksText()), actions) { choose ->
        BookActionRow(
            label = ButtonLabel(stringResource(R.string.library_network), DownloadIcons.WaitingForNetwork),
            onClick = { choose { actions.open(Destination.DownloadRules) } },
            note = ActionNote(stringResource(R.string.library_network_note)),
        )
        DeleteRow(stringResource(R.string.library_delete_all), removal) {
            choose { actions.overlay(LibraryOverlay.DeleteAll) }
        }
    }
}

/** The actions on the downloads of [book]: those that do something to a chapter of it. */
@Composable
internal fun BookSheet(
    book: DownloadsBook,
    actions: LibraryActions,
) {
    LibrarySheet(SheetHead(titleText(book.title), book.countText()), actions) { choose ->
        val ask = { action: DownloadsAction -> choose { actions.send(LibraryCommand.Act(action, book.bookId)) } }
        BookActionRow(
            label = ButtonLabel(stringResource(R.string.library_open_book), DownloadActionIcons.Open),
            onClick = { choose { actions.open(Destination.BookDetails(book.bookId)) } },
        )
        QueueRows(book, ask)
        DeleteRow(stringResource(R.string.library_book_delete), book.removal) {
            choose { actions.overlay(LibraryOverlay.DeleteBook(book.bookId)) }
        }
    }
}

@Composable
private fun QueueRows(
    book: DownloadsBook,
    ask: (DownloadsAction) -> Unit,
) {
    val offers = book.offers
    if (offers.pause > 0u) {
        BookActionRow(
            label = ButtonLabel(stringResource(R.string.library_book_pause), DownloadActionIcons.Pause),
            onClick = { ask(DownloadsAction.PAUSE) },
            // While a chapter is active the standing is of the active ones.
            note = book.standing.text()?.let { ActionNote(it) },
        )
    }
    if (offers.resume > 0u) {
        BookActionRow(
            label = ButtonLabel(stringResource(R.string.library_book_resume), DownloadActionIcons.Resume),
            onClick = { ask(DownloadsAction.RESUME) },
            note = ActionNote(pausedText(offers.resume)),
        )
    }
    if (offers.retry > 0u) {
        BookActionRow(
            label = ButtonLabel(stringResource(R.string.library_book_retry), DownloadActionIcons.Retry),
            onClick = { ask(DownloadsAction.RETRY) },
            note = ActionNote(failedText(offers.retry)),
        )
    }
}

@Composable
private fun DeleteRow(
    label: String,
    removal: DownloadsRemoval,
    onClick: () -> Unit,
) {
    HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    BookActionRow(
        label = ButtonLabel(label, DownloadActionIcons.Delete),
        onClick = onClick,
        note = ActionNote(removal.text()),
        tone = ActionTone.Danger,
    )
}

/** The sorts as radio rows; a tap applies one and closes the sheet. */
@Composable
internal fun SortSheet(
    current: DownloadsSort,
    actions: LibraryActions,
) {
    LibrarySheet(SheetHead(stringResource(R.string.library_sort)), actions) { choose ->
        Column(Modifier.selectableGroup()) {
            DownloadsSort.entries.forEach { sort ->
                AppRadioRow(
                    label = stringResource(sort.text),
                    selected = sort == current,
                    onChoose = { choose { actions.sortBy(sort) } },
                    modifier = Modifier.padding(horizontal = GatunoSpacing.lg),
                )
            }
        }
    }
}
