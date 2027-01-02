package com.gatuno.features.bookdetails.components.molecules

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.DpSize
import com.gatuno.designsystem.book.chapterNumberText
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.ReadAction
import com.gatuno.features.bookdetails.ReadLabel

/** The primary button of a book (`BOOK-C13`); [pending] is the room kept while it is not known. */
@Composable
internal fun ReadButton(
    read: ReadAction,
    onRead: (ReadAction.Read) -> Unit,
    pending: DpSize,
    modifier: Modifier = Modifier,
) {
    when (read) {
        ReadAction.None -> Unit
        ReadAction.Pending -> SkeletonBlock(pending.width, pending.height, modifier)
        is ReadAction.Read -> LabelledButton(read.label, { onRead(read) }, modifier)
    }
}

/**
 * The button names the chapter it opens when its number is known (`BOOK-C22`), and is then read aloud as a
 * sentence and not with the dot it is drawn with.
 */
@Composable
private fun LabelledButton(
    label: ReadLabel,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val words = wordsOf(label)
    val number = label.number?.let { chapterNumberText(it) }
    if (number == null) {
        AppButton(ButtonLabel(stringResource(words.alone)), onClick, modifier)
    } else {
        val spoken = stringResource(words.spoken, number)
        val named = modifier.semantics { contentDescription = spoken }
        AppButton(ButtonLabel(stringResource(words.shown, number)), onClick, named)
    }
}

private class ButtonWords(
    @param:StringRes val alone: Int,
    @param:StringRes val shown: Int,
    @param:StringRes val spoken: Int,
)

private fun wordsOf(label: ReadLabel): ButtonWords =
    when (label) {
        is ReadLabel.Start ->
            ButtonWords(
                R.string.book_details_books_start_reading,
                R.string.book_details_books_start_chapter,
                R.string.book_details_books_start_chapter_spoken,
            )
        is ReadLabel.Continue ->
            ButtonWords(
                R.string.book_details_books_continue_reading,
                R.string.book_details_books_continue_chapter,
                R.string.book_details_books_continue_chapter_spoken,
            )
    }
