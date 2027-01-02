package com.gatuno.features.bookdetails.components.organisms

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsTap
import com.gatuno.core.ids.ChapterId
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButton
import com.gatuno.designsystem.components.atoms.AppOutlinedButtonTone
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.organisms.AppBottomSheet
import com.gatuno.designsystem.download.message
import com.gatuno.designsystem.download.sizeText
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.bookdetails.DownloadsShown
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.molecules.QUIET_ALPHA
import com.gatuno.features.bookdetails.heading
import com.gatuno.features.bookdetails.line
import com.gatuno.features.bookdetails.numberName
import com.gatuno.features.bookdetails.rememberDownload

private val StateIcon = 24.dp

/** What the options of a chapter ask for. [close] is called when nothing was chosen. */
@Immutable
internal class ChapterOptionsChoices(
    val act: (BookDetailsAction) -> Unit,
    val close: () -> Unit,
)

/**
 * The options of [chapter], while it is one that failed or is downloaded (`DOWN-C6`, `DOWN-C7`). The
 * sheet closes when the chapter is no longer either, as when another screen deleted it. It waits for
 * a list that loads, so it is there again after the process was recreated.
 *
 * It has a window of its own, over everything of the app, so it is drawn only while the screen is started.
 */
@Composable
internal fun ChapterOptions(
    chapter: ChapterId,
    details: BookDetailsContent?,
    downloads: DownloadsShown,
    choices: ChapterOptionsChoices,
) {
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    val line = remember(details, chapter) { details?.chapters?.find { it.chapterId == chapter }?.line() }
    val download by rememberDownload(downloads, chapter)
    val tap = download.tap?.takeIf { it !is BookDetailsTap.Ask }
    val isListed = !details?.chapters.isNullOrEmpty()
    if (line != null && tap != null) {
        // A row of a group says its title alone, which does not say what is deleted.
        val title = if (line.grouped) line.numberName() else line.heading()
        if (lifecycle.isAtLeast(Lifecycle.State.STARTED)) ChapterOptionsSheet(title, tap, choices)
    } else if (isListed) {
        LaunchedEffect(chapter) { choices.close() }
    }
}

/** `App/Organism/Livro/Folha de downloads`, Type=Failed and Type=Downloaded. A choice slides the sheet away first. */
@Composable
private fun ChapterOptionsSheet(
    title: String,
    tap: BookDetailsTap,
    choices: ChapterOptionsChoices,
    modifier: Modifier = Modifier,
) {
    AppBottomSheet(stringResource(R.string.book_details_chapter_options), choices.close, modifier) { close ->
        Column(
            modifier =
                Modifier
                    .verticalScroll(rememberScrollState())
                    .padding(horizontal = GatunoSpacing.x2l)
                    .padding(top = GatunoSpacing.sm, bottom = GatunoSpacing.lg),
            verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        ) {
            Text(title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)
            StateTexts(tap)
            val choose = { action: BookDetailsAction ->
                close {
                    choices.close()
                    choices.act(action)
                }
            }
            Actions(tap, choose)
        }
    }
}

@Composable
private fun StateTexts(tap: BookDetailsTap) {
    when (tap) {
        is BookDetailsTap.FailedOptions -> {
            StateLine(stringResource(R.string.book_details_books_chapter_download_failed), StateLook.Failed)
            Text(
                text = stringResource(tap.reason.message),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
            )
        }
        is BookDetailsTap.DoneOptions -> StateLine(downloadedText(tap.sizeBytes), StateLook.Done)
        is BookDetailsTap.Ask -> Unit
    }
}

/** A chapter of text has no file, so there is no size to say. */
@Composable
private fun downloadedText(size: ULong): String =
    if (size == 0uL) {
        stringResource(R.string.book_details_books_download_status_done)
    } else {
        stringResource(R.string.book_details_books_chapter_downloaded, sizeText(size))
    }

private enum class StateLook { Failed, Done }

@Composable
private fun StateLine(
    text: String,
    look: StateLook,
    modifier: Modifier = Modifier,
) {
    val colors = MaterialTheme.colorScheme
    val failed = look == StateLook.Failed
    Row(
        modifier = modifier,
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Icon(
            imageVector = if (failed) DownloadIcons.Failed else DownloadIcons.Done,
            contentDescription = null,
            modifier = Modifier.size(StateIcon),
            tint = if (failed) colors.error else colors.onSurface,
        )
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
private fun Actions(
    tap: BookDetailsTap,
    onChoice: (BookDetailsAction) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(modifier.padding(top = GatunoSpacing.sm), verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        if (tap is BookDetailsTap.FailedOptions) {
            AppButton(
                label = ButtonLabel(stringResource(R.string.book_details_books_chapter_download_retry)),
                onClick = { onChoice(BookDetailsAction.RETRY) },
                modifier = Modifier.fillMaxWidth(),
            )
        }
        AppOutlinedButton(
            label = ButtonLabel(stringResource(R.string.book_details_books_chapter_download_delete)),
            onClick = { onChoice(BookDetailsAction.DELETE) },
            modifier = Modifier.fillMaxWidth(),
            tone = AppOutlinedButtonTone.Danger,
        )
    }
}
