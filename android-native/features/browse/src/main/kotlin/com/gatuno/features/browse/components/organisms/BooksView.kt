package com.gatuno.features.browse.components.organisms

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.EmptyAction
import com.gatuno.designsystem.components.molecules.ErrorView
import com.gatuno.designsystem.components.molecules.OfflineEmptyView
import com.gatuno.features.browse.BooksBody
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.R
import com.gatuno.features.browse.Waiting
import com.gatuno.features.browse.components.BrowseIcons
import com.gatuno.features.browse.components.molecules.BooksMessage

/** The view that stands in place of the books and says why there are none. */
@Composable
internal fun BooksView(
    body: BooksBody,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    val announced = modifier.semantics { liveRegion = LiveRegionMode.Polite }
    val retry = { onCommand(BooksCommand.Retry) }
    when (body) {
        BooksBody.NoBooks ->
            BooksMessage(ShellIcons.Browse, stringResource(R.string.browse_books_no_books_found), modifier)
        BooksBody.NoMatch ->
            BooksMessage(BrowseIcons.Search, stringResource(R.string.browse_books_no_books_found), modifier)
        is BooksBody.NoSavedMatch -> NoSavedMatch(body.waiting.button, onCommand, modifier)
        is BooksBody.NothingSaved -> OfflineEmptyView(retry, announced, body.waiting.button)
        BooksBody.OnlyHidden -> OnlyHidden(onCommand, modifier)
        BooksBody.Failed -> ErrorView(stringResource(R.string.browse_books_load_failed), retry, announced)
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
    BooksMessage(
        icon = BrowseIcons.Search,
        text = stringResource(R.string.browse_books_offline_no_match),
        modifier = modifier,
        action = EmptyAction(refresh, { onCommand(BooksCommand.Refresh) }, button),
    )
}

@Composable
private fun OnlyHidden(
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    BooksMessage(
        icon = ShellIcons.Browse,
        text = stringResource(R.string.browse_books_only_hidden),
        modifier = modifier,
        action =
            EmptyAction(
                ButtonLabel(stringResource(R.string.browse_books_load_more)),
                { onCommand(BooksCommand.More) },
            ),
    )
}
