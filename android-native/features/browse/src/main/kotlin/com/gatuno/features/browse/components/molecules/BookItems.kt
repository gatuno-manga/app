package com.gatuno.features.browse.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.components.molecules.book.BookCoverCard
import com.gatuno.designsystem.components.molecules.book.BookGridCard
import com.gatuno.designsystem.components.molecules.book.BookListRow
import com.gatuno.designsystem.components.molecules.book.BookMetrics
import com.gatuno.designsystem.components.molecules.book.BookSummary
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.R as DesignR

/** The two-line title area of the grid card at font scale 100. */
private val TitleArea = 34.dp
private const val TITLE_SHARE = 0.7f
private const val TEXT_LINES = 3

/** What a tap and a long press on a book do. */
@Immutable
internal class BookItemActions(
    val open: () -> Unit,
    val showActions: () -> Unit,
)

/** A book in the layout the person chose. A tap opens it (`BOOK-C11`), a long press its quick actions. */
@Composable
internal fun BookItem(
    book: BookSummary,
    mode: BrowseLayoutMode,
    actions: BookItemActions,
    modifier: Modifier = Modifier,
) {
    when (mode) {
        BrowseLayoutMode.GRID -> BookGridCard(book, actions.open, modifier, actions.showActions)
        BrowseLayoutMode.COVER_ONLY -> BookCoverCard(book, actions.open, modifier, actions.showActions)
        BrowseLayoutMode.ROWS -> BookListRow(book, actions.open, modifier.rowCard(), actions.showActions)
    }
}

/** The card behind a row: 116 dp tall over the 100 dp cover. */
@Composable
private fun Modifier.rowCard(): Modifier =
    background(MaterialTheme.colorScheme.surfaceContainerHighest, RoundedCornerShape(GatunoRadius.lg))
        .padding(GatunoSpacing.sm)

/**
 * A book before it is known, [width] wide, in the layout the person chose. The first one says
 * "Loading" to a screen reader and the others say nothing.
 */
@Composable
internal fun BookSkeleton(
    mode: BrowseLayoutMode,
    width: Dp,
    first: Boolean,
    modifier: Modifier = Modifier,
) {
    val loading = stringResource(DesignR.string.common_loading)
    Column(modifier.clearAndSetSemantics { if (first) contentDescription = loading }) {
        when (mode) {
            BrowseLayoutMode.GRID -> GridSkeleton(width)
            BrowseLayoutMode.COVER_ONLY -> CoverSkeleton(width)
            BrowseLayoutMode.ROWS -> RowSkeleton(width)
        }
    }
}

@Composable
private fun GridSkeleton(width: Dp) {
    Column {
        CoverSkeleton(width)
        Spacer(Modifier.height(GatunoSpacing.sm))
        Column(Modifier.height(TitleArea)) { SkeletonTextLine(width = width * TITLE_SHARE) }
    }
}

@Composable
private fun CoverSkeleton(width: Dp) {
    SkeletonBlock(width, width / BookMetrics.COVER_ASPECT_RATIO, Modifier.clip(RoundedCornerShape(GatunoRadius.lg)))
}

@Composable
private fun RowSkeleton(width: Dp) {
    val cover = BookMetrics.RowCover
    val texts = width - cover.width - GatunoSpacing.md - GatunoSpacing.sm * 2
    Row(Modifier.fillMaxWidth().rowCard(), horizontalArrangement = Arrangement.spacedBy(GatunoSpacing.md)) {
        SkeletonBlock(cover.width, cover.height, Modifier.clip(RoundedCornerShape(GatunoRadius.lg)))
        Column { repeat(TEXT_LINES) { SkeletonTextLine(width = if (it < 2) texts else texts * TITLE_SHARE) } }
    }
}
