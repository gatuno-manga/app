package com.gatuno.features.bookdetails.components.molecules

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.designsystem.components.ChapterIcons
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.bookdetails.ChapterDownload
import com.gatuno.features.bookdetails.ChapterMark
import com.gatuno.features.bookdetails.R
import com.gatuno.features.bookdetails.components.atoms.StatusTag
import com.gatuno.features.bookdetails.components.atoms.StatusTone
import com.gatuno.features.bookdetails.label

private val MarkIconSize = 18.dp

/** How far it was read, and its download after it or, with large text, under it. */
@Composable
internal fun ChapterStateLine(
    mark: ChapterMark,
    download: () -> ChapterDownload,
    modifier: Modifier = Modifier,
) {
    FlowRow(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
        verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
        itemVerticalAlignment = Alignment.CenterVertically,
    ) {
        MarkLine(mark)
        DownloadWords(download)
    }
}

/** A chapter with no download says nothing here; its indicator does. */
@Composable
private fun DownloadWords(download: () -> ChapterDownload) {
    val state = download().state
    if (state == BookDetailsDownload.NotDownloaded) return
    Row(horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        SmallText("·", Modifier.clearAndSetSemantics {})
        SmallText(state.label())
    }
}

/** The state is an icon and a text, so that it does not rest on the icon alone. */
@Composable
private fun MarkLine(mark: ChapterMark) {
    val done = MaterialTheme.colorScheme.primary
    when (mark) {
        ChapterMark.Unread ->
            Mark(ChapterIcons.Unread, LocalGatunoColors.current.textSecondary, R.string.book_details_chapter_unread)
        is ChapterMark.Started ->
            Mark(ChapterIcons.Started, done, stringResource(R.string.book_details_chapter_page, mark.page))
        ChapterMark.Read -> Mark(ChapterIcons.Read, done, R.string.book_details_chapter_read)
        ChapterMark.Completed -> Mark(ChapterIcons.Completed, done, R.string.book_details_chapter_completed)
        ChapterMark.Processing ->
            StatusTag(stringResource(R.string.book_details_scraping_status_process), StatusTone.Working)
        ChapterMark.ProcessingFailed ->
            StatusTag(stringResource(R.string.book_details_scraping_status_error), StatusTone.Broken)
    }
}

@Composable
private fun Mark(
    icon: ImageVector,
    tint: Color,
    text: Int,
) = Mark(icon, tint, stringResource(text))

@Composable
private fun Mark(
    icon: ImageVector,
    tint: Color,
    text: String,
) {
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.sm),
    ) {
        Icon(icon, contentDescription = null, Modifier.size(MarkIconSize), tint)
        SmallText(text)
    }
}

@Composable
private fun SmallText(
    text: String,
    modifier: Modifier = Modifier,
) = Text(
    text = text,
    modifier = modifier,
    style = MaterialTheme.typography.labelSmall,
    color = MaterialTheme.colorScheme.onSurface.copy(alpha = QUIET_ALPHA),
)
