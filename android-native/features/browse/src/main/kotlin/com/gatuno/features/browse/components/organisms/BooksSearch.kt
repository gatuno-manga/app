package com.gatuno.features.browse.components.organisms

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import com.gatuno.core.ffi.BrowseFocusRequest
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.R
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.atoms.CompactField
import com.gatuno.features.browse.components.atoms.CompactFieldOptions
import com.gatuno.features.browse.components.atoms.FieldFill

/**
 * The search field under the top bar (`BOOK-C3`). It owns its text, which starts as [opening]: the
 * core follows it and never writes it, so a late state cannot take a typed letter back, and only
 * this field recomposes with the typing. [focus] is the focus a launch intent asked for.
 */
@Composable
internal fun BooksSearch(
    opening: String,
    focus: BrowseFocusRequest?,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    var value by rememberSaveable(stateSaver = TextFieldValue.Saver) {
        mutableStateOf(TextFieldValue(opening, TextRange(opening.length)))
    }
    val requester = remember { FocusRequester() }
    TakeTheFocus(focus, requester, onCommand)
    CompactField(
        value = value,
        onValueChange = {
            val typed = it.text != value.text
            value = it
            if (typed) onCommand(BooksCommand.Search(it.text))
        },
        options = searchOptions(),
        modifier = modifier.fillMaxWidth().focusRequester(requester),
    )
}

@Composable
private fun searchOptions(): CompactFieldOptions =
    CompactFieldOptions(
        label = stringResource(R.string.browse_books_search_hint),
        hint = stringResource(R.string.browse_books_search_hint),
        leadingIcon = BrowseIcons.Search,
        clearLabel = stringResource(R.string.browse_books_search_clear),
        fill = FieldFill.Quiet,
    )

/** Gives the field the focus of a launch intent and says so, so that it is given once (`BOOK-C10`). */
@Composable
private fun TakeTheFocus(
    focus: BrowseFocusRequest?,
    requester: FocusRequester,
    onCommand: (BooksCommand) -> Unit,
) {
    val command by rememberUpdatedState(onCommand)
    val keyboard = LocalSoftwareKeyboardController.current
    LaunchedEffect(focus?.nonce) {
        if (focus != null) {
            requester.requestFocus()
            keyboard?.show()
            command(BooksCommand.FocusTaken(focus.nonce))
        }
    }
}
