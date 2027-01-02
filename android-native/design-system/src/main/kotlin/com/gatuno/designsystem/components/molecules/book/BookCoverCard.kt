package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.book.openingFrom
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors

private const val TITLE_LINES = 2
private val CellCover = ImageStyle.sized(DpSize.Unspecified, ImageCorners.Large)

/**
 * `Core/Molecule/Livro/Card` Type=Cover: the cover with the type badge, and the title over a
 * scrim on the art. The scrim fades into `color/context-menu-bg`, so the title keeps its contrast
 * in every theme. The card is as wide as the cell it is given, 2:3; [BookMetrics.CoverOnly] is
 * its design size for a skeleton.
 *
 * [onLongPress] opens the quick actions of the book (#611); null for a card that has none.
 */
@Composable
fun BookCoverCard(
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
                .aspectRatio(BookMetrics.COVER_ASPECT_RATIO)
                .bookButton(
                    bookButtonNames(book),
                    interaction,
                    BookPresses(openingFrom(book.spot, book.cover, onClick), onLongPress),
                ),
    ) {
        BookCover(book.cover, CellCover, Modifier.cardCover(book.spot).fillMaxSize(), book.blurhash)
        BadgeCorner(book.kind)
        ScrimTexts(book)
        ReadingBar(book.reading, Modifier.align(Alignment.BottomCenter))
        InteractionOverlay(interaction, Modifier.fillMaxSize())
    }
}

/** The title, and the reading under it, over the scrim and above the bar. */
@Composable
private fun BoxScope.ScrimTexts(book: BookSummary) {
    Column(Modifier.align(Alignment.BottomStart).scrim(barred = book.reading != null)) {
        Text(
            text = book.title,
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurface,
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
        book.reading?.let { ReadingLine(it) }
    }
}

/** The band at the bottom of a cover that the texts lie on, with room for the bar when [barred]. */
@Composable
private fun Modifier.scrim(barred: Boolean): Modifier {
    val shade = LocalGatunoColors.current.contextMenuBg
    val bar = if (barred) ReadingBarHeight + GatunoSpacing.xs else 0.dp
    return fillMaxWidth()
        .background(Brush.verticalGradient(listOf(Color.Transparent, shade)), BookCardShape)
        .padding(
            start = GatunoSpacing.sm,
            end = GatunoSpacing.sm,
            top = GatunoSpacing.x2l,
            bottom = GatunoSpacing.sm + bar,
        )
}
