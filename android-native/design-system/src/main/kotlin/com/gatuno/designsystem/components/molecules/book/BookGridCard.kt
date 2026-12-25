package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.DpSize
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing

private const val TITLE_LINES = 2

/** The cover slot of a grid or cover-only card: as wide as the cell, 2:3, `radius/lg`. */
private val CellCover = ImageStyle.sized(DpSize.Unspecified, ImageCorners.Large)
private val CoverShape = RoundedCornerShape(GatunoRadius.lg)

/**
 * `Core/Molecule/Livro/Card` Type=Grid: the cover with the type badge, and the title under it.
 * The title area always holds two lines, so covers in one grid row stay level at any font scale.
 * It is one button for a screen reader, named by the title and the kind; the card is as wide as
 * the cell it is given, and [BookMetrics.Grid] is its design size for a skeleton.
 */
@Composable
fun BookGridCard(
    book: BookSummary,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val interaction = remember { MutableInteractionSource() }
    Column(
        modifier = modifier.fillMaxWidth().bookButton(bookLabel(book), interaction, onClick),
    ) {
        Box(Modifier.fillMaxWidth().aspectRatio(BookMetrics.COVER_ASPECT_RATIO)) {
            BookCover(book.cover, CellCover, Modifier.fillMaxSize(), book.blurhash)
            BadgeCorner(book.kind)
            InteractionOverlay(interaction, CoverShape, Modifier.fillMaxSize())
        }
        Spacer(Modifier.height(GatunoSpacing.sm))
        Text(
            text = book.title,
            style = MaterialTheme.typography.labelLarge,
            color = MaterialTheme.colorScheme.onSurface,
            minLines = TITLE_LINES,
            maxLines = TITLE_LINES,
            overflow = TextOverflow.Ellipsis,
        )
    }
}
