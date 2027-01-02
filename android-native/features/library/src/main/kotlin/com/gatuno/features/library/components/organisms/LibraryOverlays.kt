package com.gatuno.features.library.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsRemoval
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.organisms.ConfirmDialog
import com.gatuno.designsystem.components.organisms.DangerQuestion
import com.gatuno.designsystem.download.sizeText
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryBody
import com.gatuno.features.library.LibraryCommand
import com.gatuno.features.library.LibraryOverlay
import com.gatuno.features.library.LibraryShown
import com.gatuno.features.library.R
import com.gatuno.features.library.titleText

/**
 * The sheet or the question over the page. Each has a window of its own, over everything of the app, so it is
 * drawn only while the page is started. It closes when what it is about is gone: the last download, the
 * ones of the book, or those of a user who left.
 */
@Composable
internal fun LibraryOverlays(
    overlay: LibraryOverlay?,
    shown: LibraryShown,
    sort: DownloadsSort,
    actions: LibraryActions,
) {
    if (overlay == null) return
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val body = shown.body
    val about = overlay.about()
    if (body == LibraryBody.Books && (about == null || shown.book(about) != null)) {
        if (lifecycle.isAtLeast(Lifecycle.State.STARTED)) Overlay(overlay, shown, sort, actions)
    } else if (body != LibraryBody.Loading) {
        LaunchedEffect(overlay) { actions.overlay(null) }
    }
}

private fun LibraryOverlay.about(): BookId? =
    when (this) {
        is LibraryOverlay.BookOptions -> id
        is LibraryOverlay.DeleteBook -> id
        else -> null
    }

@Composable
private fun Overlay(
    overlay: LibraryOverlay,
    shown: LibraryShown,
    sort: DownloadsSort,
    actions: LibraryActions,
) {
    val removal = shown.removal
    when (overlay) {
        LibraryOverlay.Sorts -> SortSheet(sort, actions)
        LibraryOverlay.Options -> removal?.let { OptionsSheet(it, actions) }
        LibraryOverlay.DeleteAll -> removal?.let { DeleteQuestion(allQuestion(it), null, actions) }
        is LibraryOverlay.BookOptions -> shown.book(overlay.id)?.let { BookSheet(it, actions) }
        is LibraryOverlay.DeleteBook ->
            shown.book(overlay.id)?.let { DeleteQuestion(bookQuestion(it), overlay.id, actions) }
    }
}

@Composable
private fun DeleteQuestion(
    question: DangerQuestion,
    book: BookId?,
    actions: LibraryActions,
) {
    ConfirmDialog(
        question = question,
        onConfirm = {
            actions.overlay(null)
            actions.send(LibraryCommand.Act(DownloadsAction.DELETE, book))
        },
        onCancel = { actions.overlay(null) },
    )
}

@Composable
private fun allQuestion(removal: DownloadsRemoval): DangerQuestion =
    DangerQuestion(
        title = stringResource(R.string.library_delete_all_title),
        text = removal.question(R.plurals.library_delete_all_body),
        confirm = stringResource(R.string.library_delete_confirm),
    )

@Composable
private fun bookQuestion(book: DownloadsBook): DangerQuestion =
    DangerQuestion(
        title = stringResource(R.string.library_delete_book_title, titleText(book.title)),
        text = book.removal.question(R.plurals.library_delete_book_body),
        confirm = stringResource(R.string.library_delete_confirm),
    )

@Composable
private fun DownloadsRemoval.question(text: Int): String =
    pluralStringResource(text, chapters.toInt(), chapters.toInt(), sizeText(bytes))
