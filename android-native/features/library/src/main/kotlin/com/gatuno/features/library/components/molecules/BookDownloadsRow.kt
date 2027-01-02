package com.gatuno.features.library.components.molecules

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsBook
import com.gatuno.core.ffi.DownloadsStanding
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.DownloadActionIcons
import com.gatuno.designsystem.components.DownloadIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.components.molecules.book.BookCover
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.library.BookLine
import com.gatuno.features.library.LibraryActions
import com.gatuno.features.library.LibraryOverlay
import com.gatuno.features.library.R
import com.gatuno.features.library.components.atoms.SmallText
import com.gatuno.features.library.countText
import com.gatuno.features.library.text
import com.gatuno.features.library.titleText

private val RowCover = ImageStyle.sized(DpSize(48.dp, 72.dp), ImageCorners.Medium)
private val StandingIcon = 14.dp
private const val TITLE_LINES = 2

/**
 * A book with downloads: a tap opens it, and a screen reader hears the title, the counts and the state as one
 * item. The button of its options is another, named after the book.
 */
@Composable
internal fun BookDownloadsRow(
    line: BookLine,
    actions: LibraryActions,
    modifier: Modifier = Modifier,
) {
    val book = line.book
    val title = titleText(book.title)
    Column(modifier.fillMaxWidth()) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            BookItem(book, title, { actions.open(Destination.BookDetails(book.bookId)) }, Modifier.weight(1f))
            AppIconButton(
                icon = DownloadActionIcons.More,
                contentDescription = stringResource(R.string.library_book_options, title),
                onClick = { actions.overlay(LibraryOverlay.BookOptions(book.bookId)) },
            )
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outline)
    }
}

@Composable
private fun BookItem(
    book: DownloadsBook,
    title: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val open = stringResource(R.string.library_open_book)
    Row(
        modifier =
            modifier
                .clickable(onClickLabel = open, role = Role.Button, onClick = onClick)
                .padding(vertical = GatunoSpacing.md),
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        BookCover(book.cover?.let { ImageResource.Cover(book.bookId, it) }, RowCover)
        RowTexts(title, book)
    }
}

@Composable
private fun RowTexts(
    title: String,
    book: DownloadsBook,
    modifier: Modifier = Modifier,
) {
    Column(modifier, verticalArrangement = Arrangement.spacedBy(GatunoSpacing.xs)) {
        Text(
            text = title,
            style = MaterialTheme.typography.labelLarge,
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
        SmallText(book.countText())
        StandingLine(book.standing)
    }
}

/** The state is an icon and words, so that it does not rest on the icon alone. */
@Composable
private fun StandingLine(standing: DownloadsStanding) {
    val text = standing.text() ?: return
    val look = standing.look() ?: return
    Row(
        horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.xs),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(look.icon, contentDescription = null, Modifier.size(StandingIcon), look.tint)
        Text(text, style = MaterialTheme.typography.labelSmall)
    }
}

@Immutable
private data class Look(
    val icon: ImageVector,
    val tint: Color,
)

@Composable
private fun DownloadsStanding.look(): Look? {
    val scheme = MaterialTheme.colorScheme
    return when (this) {
        is DownloadsStanding.Downloading -> Look(DownloadIcons.Download, scheme.primary)
        is DownloadsStanding.Queued -> Look(DownloadIcons.Queued, scheme.onSurface)
        is DownloadsStanding.WaitingForUnmeteredNetwork -> Look(DownloadIcons.WaitingForNetwork, scheme.onSurface)
        is DownloadsStanding.WaitingForConnection -> Look(DownloadIcons.WaitingForConnection, scheme.onSurface)
        is DownloadsStanding.Failed -> Look(DownloadIcons.Failed, scheme.error)
        is DownloadsStanding.Paused -> Look(DownloadActionIcons.Pause, scheme.onSurface)
        DownloadsStanding.Settled -> null
    }
}
