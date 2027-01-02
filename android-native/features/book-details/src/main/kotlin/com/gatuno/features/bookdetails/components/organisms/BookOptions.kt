package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsDownloadAll
import com.gatuno.core.ffi.BookDetailsDownloads
import com.gatuno.core.ffi.BookDetailsRemoval
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.molecules.AppSwitchRow
import com.gatuno.designsystem.components.molecules.ListItemText
import com.gatuno.designsystem.components.molecules.book.ActionNote
import com.gatuno.designsystem.components.molecules.book.ActionTone
import com.gatuno.designsystem.components.molecules.book.BookActionRow
import com.gatuno.designsystem.components.organisms.AppBottomSheet
import com.gatuno.designsystem.download.sizeText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA

private val RowIcon = 24.dp

/** The one language listed, which the options are of: as a sentence names it, and its chapters. */
@Immutable
internal data class OptionsLanguage(
    val name: String,
    val chapters: Int?,
)

/** What the options of the book ask for. [close] is called when the sheet was left. */
@Immutable
internal class BookOptionsChoices(
    val onBook: (BookDetailsAction) -> Unit,
    val automatic: (AutomaticDownload) -> Unit,
    val close: () -> Unit,
)

/**
 * `App/Organism/Livro/Folha de opções`: the downloads of the whole book (`BOOK-C19`). A choice slides the
 * sheet away first; the switch stays, and moves when the object says so.
 */
@Composable
internal fun BookOptionsSheet(
    title: String,
    downloads: BookDetailsDownloads,
    choices: BookOptionsChoices,
    modifier: Modifier = Modifier,
    language: OptionsLanguage? = null,
) {
    val name = stringResource(R.string.book_details_books_options_title)
    AppBottomSheet(name, choices.close, modifier) { close ->
        val choose = { choice: () -> Unit ->
            close {
                choices.close()
                choice()
            }
        }
        Column(Modifier.verticalScroll(rememberScrollState()).padding(bottom = GatunoSpacing.lg)) {
            Head(name, title)
            DownloadAllRow(downloads.downloadAll, language) {
                choose { choices.onBook(BookDetailsAction.DOWNLOAD) }
            }
            AutomaticRow(downloads.automatic, language, choices.automatic)
            downloads.removal?.let { removal ->
                DeleteAllRow(removal) { choose { choices.onBook(BookDetailsAction.DELETE) } }
            }
        }
    }
}

@Composable
private fun Head(
    name: String,
    title: String,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier =
            modifier
                .padding(horizontal = GatunoSpacing.x2l)
                .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.md),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
    ) {
        Text(name, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
        Text(
            text = title,
            style = MaterialTheme.typography.labelSmall,
            color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
        )
    }
}

/** Off while the chapter list of the whole book is read, and away from the server, which it says. */
@Composable
private fun DownloadAllRow(
    state: BookDetailsDownloadAll,
    language: OptionsLanguage?,
    onClick: () -> Unit,
) {
    val label =
        if (language == null) {
            stringResource(R.string.book_details_books_download_all)
        } else {
            stringResource(R.string.book_details_books_download_all_in, language.name)
        }
    BookActionRow(
        label = ButtonLabel(label, DownloadIcons.Download),
        onClick = onClick,
        note = ActionNote(downloadAllNote(state, language), isAvailable = state == BookDetailsDownloadAll.AVAILABLE),
    )
}

@Composable
private fun downloadAllNote(
    state: BookDetailsDownloadAll,
    language: OptionsLanguage?,
): String {
    val chapters = language?.chapters
    return when {
        state == BookDetailsDownloadAll.NEEDS_SERVER ->
            stringResource(R.string.book_details_books_download_all_offline)
        language == null -> stringResource(R.string.book_details_books_download_all_subtitle)
        chapters == null -> stringResource(R.string.book_details_books_download_all_in_subtitle_uncounted)
        else -> pluralStringResource(R.plurals.book_details_books_download_all_in_subtitle, chapters, chapters)
    }
}

@Composable
private fun AutomaticRow(
    setting: AutomaticDownload,
    language: OptionsLanguage?,
    onChange: (AutomaticDownload) -> Unit,
    modifier: Modifier = Modifier,
) {
    val note =
        if (language == null) {
            stringResource(R.string.book_details_books_auto_download_subtitle)
        } else {
            stringResource(R.string.book_details_books_auto_download_in_subtitle, language.name)
        }
    AppSwitchRow(
        text =
            ListItemText(stringResource(R.string.book_details_books_auto_download), note),
        checked = setting == AutomaticDownload.ENABLED,
        onChange = { onChange(if (it) AutomaticDownload.ENABLED else AutomaticDownload.DISABLED) },
        modifier = modifier.padding(horizontal = GatunoSpacing.x2l),
    ) {
        // The texts of the row start where those of the other rows do.
        Icon(
            DownloadActionIcons.Retry,
            contentDescription = null,
            Modifier.padding(end = GatunoSpacing.xs).size(RowIcon),
        )
    }
}

@Composable
private fun DeleteAllRow(
    removal: BookDetailsRemoval,
    onClick: () -> Unit,
) {
    HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    val chapters = removal.chapters.toInt()
    val note =
        pluralStringResource(
            R.plurals.book_details_books_delete_all_downloads_subtitle,
            chapters,
            chapters,
            sizeText(removal.sizeBytes),
        )
    BookActionRow(
        label =
            ButtonLabel(
                stringResource(R.string.book_details_books_delete_all_downloads),
                DownloadActionIcons.Delete,
            ),
        onClick = onClick,
        note = ActionNote(note),
        tone = ActionTone.Danger,
    )
}
