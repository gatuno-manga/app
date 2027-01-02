package com.gatuno.features.home.latest.components

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.HistoryIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageErrorLabel
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.components.molecules.book.BookCover
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private val CoverWidth = 56.dp
private val CoverHeight = 84.dp
private val CoverStyle = ImageStyle(DpSize(CoverWidth, CoverHeight), ImageCorners.Large, ImageErrorLabel.Hidden)
private val LineHeight = 14.dp
private val TitleLine = 200.dp
private val ChapterLine = 150.dp
private val WhenLine = 90.dp

/** The three lines of an entry, as they are written. */
@Immutable
internal data class HistoryTexts(
    val title: String,
    val chapter: String,
    val time: String,
)

/** The button that opens the book of an entry, named [label] for a screen reader. */
@Immutable
internal data class BookButton(
    val label: String,
    val onClick: () -> Unit,
)

/**
 * `App/Molecule/Histórico/Linha`: one book of one day. The row opens the chapter and is read as one
 * item; [book] is the button at its end, none for a book that is not saved.
 */
@Composable
internal fun HistoryRow(
    cover: ImageResource?,
    texts: HistoryTexts,
    onClick: () -> Unit,
    book: BookButton?,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(GatunoRadius.md))
                .clickable(role = Role.Button, onClick = onClick)
                .padding(start = GatunoSpacing.xs, top = GatunoSpacing.sm, bottom = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BookCover(cover, CoverStyle)
        Lines(texts, Modifier.weight(1f))
        book?.let { AppIconButton(HistoryIcons.Book, it.label, it.onClick) }
    }
}

@Composable
private fun Lines(
    texts: HistoryTexts,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Text(texts.title, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurface)
        Text(texts.chapter, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurface)
        Text(
            text = texts.time,
            style = MaterialTheme.typography.labelMedium,
            color = LocalGatunoColors.current.textSecondary,
        )
    }
}

/** A [HistoryRow] that is loading; it is left out of semantics. */
@Composable
internal fun HistoryRowSkeleton(modifier: Modifier = Modifier) {
    Row(
        modifier = modifier.fillMaxWidth().padding(start = GatunoSpacing.xs, top = GatunoSpacing.sm),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        SkeletonBlock(CoverWidth, CoverHeight)
        Column(verticalArrangement = Arrangement.spacedBy(GatunoSpacing.sm)) {
            SkeletonTextLine(width = TitleLine, height = LineHeight)
            SkeletonTextLine(width = ChapterLine, height = LineHeight)
            SkeletonTextLine(width = WhenLine, height = LineHeight)
        }
    }
}
