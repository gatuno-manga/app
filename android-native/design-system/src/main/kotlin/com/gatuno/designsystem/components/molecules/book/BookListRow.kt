package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.book.openingFrom
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private const val DESCRIPTION_LINES = 3

/**
 * `Core/Molecule/Livro/Card` Type=List: a 70 by 100 dp cover with the type badge, the title on
 * one line and the description on up to three, each ellipsised. The row is at least 100 dp high
 * and grows with the font scale; its width is the one it is given ([BookMetrics.Row] is the
 * design size for a skeleton). It is one button for a screen reader, named by the title and the
 * kind.
 *
 * [onLongPress] opens the quick actions of the book (#611); null for a card that has none.
 */
@Composable
fun BookListRow(
    book: BookSummary,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongPress: (() -> Unit)? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    Box(
        modifier =
            modifier
                .fillMaxWidth()
                .heightIn(min = BookMetrics.RowCover.height)
                .bookButton(
                    bookButtonNames(book),
                    interaction,
                    BookPresses(openingFrom(book.spot, book.cover, onClick), onLongPress),
                ),
    ) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
            RowArt(book)
            RowTexts(book, Modifier.weight(1f))
        }
        InteractionOverlay(interaction, Modifier.matchParentSize())
    }
}

/** The cover of the row, with its badge and its bar. */
@Composable
private fun RowArt(book: BookSummary) {
    Box {
        BookCover(book.cover, ImageStyle.RowCover, Modifier.cardCover(book.spot), book.blurhash)
        BadgeCorner(book.kind, Modifier.matchParentSize())
        Box(Modifier.matchParentSize(), contentAlignment = Alignment.BottomCenter) {
            ReadingBar(book.reading)
        }
    }
}

@Composable
private fun RowTexts(
    book: BookSummary,
    modifier: Modifier = Modifier,
) {
    Column(modifier) {
        Text(
            text = book.title,
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurface,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        book.reading?.let { ReadingLine(it) }
        if (!book.description.isNullOrBlank()) {
            Text(
                text = book.description,
                style = MaterialTheme.typography.bodySmall,
                color = LocalGatunoColors.current.textSecondary,
                maxLines = DESCRIPTION_LINES,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}
