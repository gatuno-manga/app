package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsRemoval
import com.gatuno.designsystem.components.organisms.ConfirmDialog
import com.gatuno.designsystem.components.organisms.DangerQuestion
import com.gatuno.designsystem.download.sizeText
import com.gatuno.features.bookdetails.BookDetailsActions
import com.gatuno.features.bookdetails.BookDetailsCommand
import com.gatuno.features.bookdetails.BookOverlay
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.LanguageChoices
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.listedLanguage

/**
 * The options of the book, and the question before a delete. They have windows of their own, over
 * everything of the app, so they are drawn only while the screen is started. The sheet gives way to a
 * notice, which shows on the page; a question is not asked once there is nothing to delete.
 */
@Composable
internal fun BookOverlays(
    overlay: BookOverlay?,
    details: BookDetailsContent?,
    downloads: DownloadsShown,
    actions: BookDetailsActions,
) {
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    if (overlay == null || details == null || !lifecycle.isAtLeast(Lifecycle.State.STARTED)) return
    val book = downloads.book
    val close = { actions.overlay(null) }
    when (overlay) {
        BookOverlay.Options -> {
            LaunchedEffect(book.notice) { if (book.notice != null) close() }
            BookOptionsSheet(details.book.title, book, choicesOf(actions), language = optionsLanguage(details))
        }
        BookOverlay.Language -> LanguageOverlay(details, actions, close)
        BookOverlay.DeleteAll ->
            Question(book.removal, R.string.book_details_books_delete_all_title, close) {
                actions.send(BookDetailsCommand.OnBook(BookDetailsAction.DELETE))
            }
        BookOverlay.DeleteSelection -> {
            // Restored before the selection is, it waits for it.
            val selection = book.selection ?: return
            Question(selection.removal, title = null, close) {
                actions.send(BookDetailsCommand.OnSelection(BookDetailsAction.DELETE))
            }
        }
    }
}

@Composable
private fun LanguageOverlay(
    details: BookDetailsContent,
    actions: BookDetailsActions,
    onClose: () -> Unit,
) = LanguageSheet(
    choices = LanguageChoices(details.languages, details.language),
    onChoose = { actions.send(BookDetailsCommand.SetLanguage(it)) },
    onClose = onClose,
)

@Composable
private fun optionsLanguage(details: BookDetailsContent): OptionsLanguage? {
    val name = details.listedLanguage(LocalConfiguration.current.locales[0]) ?: return null
    val chapters = details.languages.firstOrNull { it.code == details.language }?.chapters
    return OptionsLanguage(name, chapters?.toInt())
}

private fun choicesOf(actions: BookDetailsActions) =
    BookOptionsChoices(
        onBook = { action ->
            if (action == BookDetailsAction.DELETE) {
                actions.overlay(BookOverlay.DeleteAll)
            } else {
                actions.send(BookDetailsCommand.OnBook(action))
            }
        },
        automatic = { actions.send(BookDetailsCommand.Automatic(it)) },
        close = { actions.overlay(null) },
    )

/** "Delete N downloads?", or [title], with what [removal] frees. It closes when there is nothing to remove. */
@Composable
private fun Question(
    removal: BookDetailsRemoval?,
    title: Int?,
    onClose: () -> Unit,
    onConfirm: () -> Unit,
) {
    if (removal == null) {
        val close by rememberUpdatedState(onClose)
        LaunchedEffect(Unit) { close() }
        return
    }
    val chapters = removal.chapters.toInt()
    val size = sizeText(removal.sizeBytes)
    val question =
        DangerQuestion(
            title =
                title?.let { stringResource(it) }
                    ?: pluralStringResource(R.plurals.book_details_books_delete_chapters_title, chapters, chapters),
            text = pluralStringResource(R.plurals.book_details_books_delete_chapters_body, chapters, chapters, size),
            confirm = stringResource(R.string.book_details_books_delete_confirm),
        )
    ConfirmDialog(
        question,
        onConfirm = {
            onClose()
            onConfirm()
        },
        onCancel = onClose,
    )
}
