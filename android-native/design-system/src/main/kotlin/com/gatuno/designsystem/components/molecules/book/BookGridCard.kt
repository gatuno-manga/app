package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.book.openingFrom
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.theme.GatunoSpacing

private const val TITLE_LINES = 2

/** The cover slot of a grid or cover-only card: as wide as the cell, 2:3, `radius/lg`. */
private val CellCover = ImageStyle.sized(DpSize.Unspecified, ImageCorners.Large)

/**
 * `Core/Molecule/Livro/Card` Type=Grid: the cover with the type badge, and the title under it.
 * With no reading, the title area always holds two lines, so covers in one grid row stay level at
 * any font scale; the line of a reading comes right after the title.
 * It is one button for a screen reader, named by the title and the kind; the card is as wide as
 * the cell it is given, and [BookMetrics.Grid] is its design size for a skeleton.
 *
 * [onLongPress] opens the quick actions of the book (#611); null for a card that has none.
 */
@Composable
fun BookGridCard(
    book: BookSummary,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    onLongPress: (() -> Unit)? = null,
) {
    val interaction = remember { MutableInteractionSource() }
    Column(
        modifier =
            modifier.fillMaxWidth().bookButton(
                bookButtonNames(book),
                interaction,
                BookPresses(openingFrom(book.spot, book.cover, onClick), onLongPress),
            ),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(BookMetrics.COVER_ASPECT_RATIO)) {
            BookCover(book.cover, CellCover, Modifier.cardCover(book.spot).fillMaxSize(), book.blurhash)
            BadgeCorner(book.kind)
            ReadingBar(book.reading, Modifier.align(Alignment.BottomCenter))
            InteractionOverlay(interaction, Modifier.fillMaxSize())
        }
        Spacer(Modifier.height(GatunoSpacing.sm))
        GridTexts(book)
    }
}

/** With no reading the title holds two lines; with one, the line follows the title at once. */
@Composable
private fun GridTexts(book: BookSummary) {
    val reading = book.reading
    GridTitle(book.title, lines = if (reading == null) TITLE_LINES else 1)
    if (reading != null) {
        Spacer(Modifier.height(GatunoSpacing.xs))
        ReadingLine(reading)
    }
}

@Composable
private fun GridTitle(
    title: String,
    lines: Int,
    modifier: Modifier = Modifier,
) {
    Text(
        text = title,
        modifier = modifier,
        style = MaterialTheme.typography.labelLarge,
        color = MaterialTheme.colorScheme.onSurface,
        minLines = lines,
        maxLines = TITLE_LINES,
        overflow = TextOverflow.Ellipsis,
    )
}
