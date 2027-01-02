package com.gatuno.features.reader

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppTextButton
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.gatunoColors

internal const val END_TAG = "reader-end"

private val OfflineIconSize = 20.dp

/**
 * What is under the last page or block of a chapter (`App/Organism/Leitor/Fim do capítulo`,
 * `READ-C32`): the chapter that ends, its credits, the one that comes next and the way back to the
 * book. It is no part of the chapter.
 */
@Composable
internal fun EndPanel(
    chapter: ReaderChapter,
    actions: ReaderActions,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier.fillMaxWidth().testTag(END_TAG).padding(vertical = GatunoSpacing.x2l),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.x2l),
    ) {
        Ended(chapter)
        if (chapter.scanGroups.isNotEmpty()) CreditsPanel(chapter)
        if (chapter.next == ReaderNeighbour.None) LastChapter(chapter, actions) else UpNext(chapter, actions)
    }
}

@Composable
private fun Ended(chapter: ReaderChapter) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
        Caption(stringResource(R.string.reader_end_title))
        Text(
            chapterName(chapter.title, chapter.number),
            Modifier.semantics { heading() },
            style = MaterialTheme.typography.titleLarge,
        )
    }
}

/** The title of a chapter, or its number when it has none. */
@Composable
private fun chapterName(
    title: String?,
    number: String,
): String = title?.takeIf { it.isNotBlank() } ?: stringResource(R.string.reader_reading_chapter_number, number)

@Composable
private fun Caption(text: String) {
    Text(text, style = MaterialTheme.typography.labelMedium, color = gatunoColors().textMuted)
}

/**
 * The next chapter, by its name when this device has it saved. One that cannot be opened now, not
 * downloaded with the server away, says so and its button takes no tap (`READ-O5`).
 */
@Composable
private fun UpNext(
    chapter: ReaderChapter,
    actions: ReaderActions,
) {
    val neighbour = chapter.next
    val next =
        (neighbour as? ReaderNeighbour.Available)?.chapterId
            ?: (neighbour as? ReaderNeighbour.NotDownloaded)?.chapterId
    val state = if (neighbour is ReaderNeighbour.Available) ButtonState.Enabled else ButtonState.Disabled
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        chapter.nextName?.takeIf { it.chapterId == next }?.let {
            Column {
                Caption(stringResource(R.string.reader_end_up_next))
                Text(chapterName(it.title, it.number), style = MaterialTheme.typography.bodyLarge)
            }
        }
        if (state == ButtonState.Disabled) NotDownloaded()
        AppButton(ButtonLabel(stringResource(R.string.reader_end_next)), actions.onNext, Modifier.fillMaxWidth(), state)
        AppTextButton(
            ButtonLabel(stringResource(R.string.reader_end_back)),
            { actions.onBackToBook(chapter.bookId) },
            Modifier.fillMaxWidth(),
        )
    }
}

@Composable
private fun NotDownloaded() {
    Row(
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(DownloadIcons.WaitingForConnection, null, Modifier.size(OfflineIconSize))
        Text(stringResource(R.string.reader_end_not_downloaded), style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun LastChapter(
    chapter: ReaderChapter,
    actions: ReaderActions,
) {
    Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        Text(
            stringResource(R.string.reader_end_last),
            style = MaterialTheme.typography.bodyLarge,
            textAlign = TextAlign.Start,
        )
        AppButton(
            ButtonLabel(stringResource(R.string.reader_end_back)),
            { actions.onBackToBook(chapter.bookId) },
            Modifier.fillMaxWidth(),
        )
    }
}
