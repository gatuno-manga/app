package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Connection
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.BookOpenIcon
import com.gatuno.designsystem.components.DownloadIcon
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.components.molecules.book.ActionNote
import com.gatuno.designsystem.components.molecules.book.BookActionRow
import com.gatuno.designsystem.components.molecules.book.BookCover
import com.gatuno.designsystem.components.molecules.book.BookSummary
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private const val TITLE_LINES = 2
private val SheetCover = ImageStyle.sized(DpSize(56.dp, 84.dp), ImageCorners.Large)

/** What the quick-actions sheet asks for. [close] is called when it is dismissed with nothing chosen. */
@Immutable
internal class BookActionsChoices(
    val open: () -> Unit,
    val download: () -> Unit,
    val close: () -> Unit,
)

/**
 * `App/Organism/Livro/Ações rápidas`: what a long press on a book card opens (`BOOK-G7`). The cover,
 * the title and the kind of [book], then its actions. A choice slides the sheet away first. While
 * [connection] is offline a whole book cannot be downloaded (`DOWN-O2`).
 *
 * The frames also draw "Save to library", which is #872, and "Mark as
 * read", which the api has for chapters only.
 */
@Composable
internal fun BookActionsSheet(
    book: BookSummary,
    connection: Connection,
    choices: BookActionsChoices,
    modifier: Modifier = Modifier,
) {
    AppBottomSheet(stringResource(R.string.book_actions), choices.close, modifier) { close ->
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = GatunoSpacing.x2l)) {
            BookHeader(book)
            HorizontalDivider(color = MaterialTheme.colorScheme.outline)
            BookActionRow(
                label = ButtonLabel(stringResource(R.string.book_actions_open), BookOpenIcon),
                onClick = { close(choices.open) },
            )
            BookActionRow(
                label = ButtonLabel(stringResource(R.string.book_actions_download), DownloadIcon),
                onClick = { close(choices.download) },
                note =
                    ActionNote(stringResource(R.string.book_actions_needs_server), isAvailable = false)
                        .takeIf { connection.isOffline() },
            )
        }
    }
}

private fun Connection.isOffline(): Boolean = this == Connection.OFFLINE

@Composable
private fun BookHeader(
    book: BookSummary,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .padding(horizontal = GatunoSpacing.x2l)
                .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.lg),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.lg),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BookCover(book.cover, SheetCover, blurhash = book.blurhash)
        HeaderTexts(book)
    }
}

@Composable
private fun HeaderTexts(
    book: BookSummary,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Text(
            text = book.title,
            modifier = Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleSmall,
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
        book.kind?.let {
            Text(
                text = stringResource(it.label),
                style = MaterialTheme.typography.bodySmall,
                color = LocalGatunoColors.current.textSecondary,
            )
        }
    }
}
