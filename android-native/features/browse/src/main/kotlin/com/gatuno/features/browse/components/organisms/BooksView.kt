package com.gatuno.features.browse.components.organisms

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.MessageView
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.features.browse.BooksBody
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.R
import com.gatuno.features.browse.Waiting
import com.gatuno.features.browse.components.BrowseIcons

/** The view that stands in place of the books and says why there are none. */
@Composable
internal fun BooksView(
    body: BooksBody,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
    @StringRes reason: Int? = null,
) {
    val retry = { onCommand(BooksCommand.Retry) }
    when (body) {
        BooksBody.NoBooks ->
            MessageView(ShellIcons.Browse, stringResource(R.string.browse_books_no_books_found), modifier)
        BooksBody.NoMatch ->
            MessageView(BrowseIcons.Search, stringResource(R.string.browse_books_no_books_found), modifier)
        is BooksBody.NoSavedMatch -> NoSavedMatch(body.waiting.button, onCommand, modifier)
        is BooksBody.NothingSaved -> OfflineEmptyView(retry, modifier, body.waiting.button)
        BooksBody.OnlyHidden -> OnlyHidden(onCommand, modifier)
        BooksBody.Failed ->
            ErrorView(stringResource(reason ?: R.string.browse_books_load_failed), retry, modifier)
        // The list draws these two itself.
        BooksBody.Loading, is BooksBody.Listed -> Unit
    }
}

private val Waiting.button: ButtonState
    get() = if (this == Waiting.Yes) ButtonState.Loading else ButtonState.Enabled

/** The load is at rest, so Retry would do nothing: the way on is to ask the server again. */
@Composable
private fun NoSavedMatch(
    button: ButtonState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    val refresh = ButtonLabel(stringResource(R.string.browse_books_refresh))
    MessageView(
        icon = BrowseIcons.Search,
        text = stringResource(R.string.browse_books_offline_no_match),
        modifier = modifier,
        action = { AppOutlinedButton(refresh, { onCommand(BooksCommand.Refresh) }, state = button) },
    )
}

@Composable
private fun OnlyHidden(
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    MessageView(
        icon = ShellIcons.Browse,
        text = stringResource(R.string.browse_books_only_hidden),
        modifier = modifier,
        action = {
            val more = ButtonLabel(stringResource(R.string.browse_books_load_more))
            AppOutlinedButton(more, { onCommand(BooksCommand.More) })
        },
    )
}
