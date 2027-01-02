package com.gatuno.features.browse.components.molecules

import androidx.annotation.StringRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import com.gatuno.core.ffi.BrowseState
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.LoadMoreFooter
import com.gatuno.designsystem.components.molecules.LoadMoreState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.browse.BooksCommand
import com.gatuno.features.browse.BooksFooter
import com.gatuno.features.browse.R

// Every note of the list that is not a view of its own: over the books, after them and in the
// filter sheet. Which one shows is decided in `BooksBody.kt`.

/** A line of the list about itself, announced when it appears (`BOOK-A3`). */
@Composable
internal fun BooksNote(
    text: String,
    modifier: Modifier = Modifier,
    align: TextAlign = TextAlign.Start,
) {
    Text(
        text = text,
        modifier = modifier.fillMaxWidth().semantics { liveRegion = LiveRegionMode.Polite },
        style = MaterialTheme.typography.bodySmall,
        color = LocalGatunoColors.current.textSecondary,
        textAlign = align,
    )
}

/** Over the saved books (`BOOK-O1`); with filters applied it says what they can hide (`BOOK-O6`). */
@Composable
internal fun SavedBooksNote(
    state: BrowseState,
    modifier: Modifier = Modifier,
) {
    val saved = stringResource(R.string.browse_books_offline_notice)
    val limits = stringResource(R.string.browse_books_offline_filters_notice)
    BooksNote(if (state.activeFilters.isEmpty()) saved else "$saved $limits", modifier)
}

/** What follows the last book. */
@Composable
internal fun BooksEnd(
    footer: BooksFooter,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
    @StringRes reason: Int? = null,
) {
    when (footer) {
        BooksFooter.Nothing -> Unit
        BooksFooter.Loading -> LoadMoreFooter(LoadMoreState.Loading, modifier)
        BooksFooter.AppendFailed -> FailedEnd(reason ?: R.string.browse_books_load_more_error, onCommand, modifier)
        BooksFooter.RefreshFailed -> FailedEnd(reason ?: R.string.browse_books_load_failed, onCommand, modifier)
        BooksFooter.Paused -> PausedEnd(ButtonState.Enabled, onCommand, modifier)
        BooksFooter.PausedRefreshing -> PausedEnd(ButtonState.Loading, onCommand, modifier)
        BooksFooter.EndOfSaved ->
            BooksNote(
                stringResource(R.string.browse_books_offline_end_of_list),
                modifier.padding(GatunoSpacing.lg),
                TextAlign.Center,
            )
        BooksFooter.OnRequest -> OnRequestEnd(onCommand, modifier)
    }
}

@Composable
private fun FailedEnd(
    @StringRes message: Int,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    val state = LoadMoreState.Failed(stringResource(message)) { onCommand(BooksCommand.Retry) }
    LoadMoreFooter(state, modifier)
}

/**
 * Paging is paused (`BOOK-O3`). Pull to refresh has no accessibility action, so the note itself has
 * one besides the button (`BOOK-A3`).
 */
@Composable
private fun PausedEnd(
    button: ButtonState,
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    val action = stringResource(R.string.browse_books_offline_refresh_action)
    val refresh = {
        onCommand(BooksCommand.Refresh)
        true
    }
    EndColumn(modifier) {
        BooksNote(
            text = stringResource(R.string.browse_books_offline_paging_paused),
            modifier = Modifier.semantics { customActions = listOf(CustomAccessibilityAction(action, refresh)) },
            align = TextAlign.Center,
        )
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.browse_books_refresh)),
            onClick = { onCommand(BooksCommand.Refresh) },
            state = button,
        )
    }
}

@Composable
private fun OnRequestEnd(
    onCommand: (BooksCommand) -> Unit,
    modifier: Modifier = Modifier,
) {
    EndColumn(modifier) {
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.browse_books_load_more)),
            onClick = { onCommand(BooksCommand.More) },
        )
    }
}

@Composable
private fun EndColumn(
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Column(
        modifier = modifier.fillMaxWidth().padding(GatunoSpacing.lg),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        content()
    }
}
