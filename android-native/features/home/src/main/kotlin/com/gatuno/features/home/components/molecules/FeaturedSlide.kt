package com.gatuno.features.home.components.molecules

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.HomeBook
import com.gatuno.designsystem.book.CoverSpot
import com.gatuno.designsystem.book.cardCover
import com.gatuno.designsystem.book.openingFrom
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.BackdropImage
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ImageCorners
import com.gatuno.designsystem.components.atoms.ImageStyle
import com.gatuno.designsystem.components.atoms.SkeletonBlock
import com.gatuno.designsystem.components.atoms.SkeletonTextLine
import com.gatuno.designsystem.components.molecules.book.BookCover
import com.gatuno.designsystem.theme.GatunoRadius
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.features.home.R
import com.gatuno.features.home.coverImage
import com.gatuno.designsystem.R as DesignR

private const val TITLE_LINES = 2

/** The stops of `gradient-overlay`, on the page colour so that it fades into the page in every theme. */
private const val VEIL_TOP = 0.25f
private const val VEIL_MIDDLE = 0.6f
private const val VEIL_MIDDLE_AT = 0.7f

private val ButtonSize = 104.dp to 48.dp
private const val SHORT_LINE = 0.6f

/** A featured [book] and where it is in the carousel, [position] counted from 1. */
@Immutable
internal data class FeaturedBook(
    val book: HomeBook,
    val position: Int,
    val count: Int,
)

/**
 * A slide of the carousel: the cover, the title, the description and "Read now" on a panel, over
 * the blurred cover. The heading says the position and the count before the title (`HOME-G5`).
 */
@Composable
internal fun FeaturedSlide(
    featured: FeaturedBook,
    style: FeaturedPanelStyle,
    onRead: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val cover = featured.book.coverImage()
    val spot = CoverSpot(featured.book.bookId, "featured")
    Box(modifier.fillMaxSize().clipToBounds(), contentAlignment = Alignment.Center) {
        Box(Modifier.matchParentSize().background(MaterialTheme.colorScheme.surfaceContainerHighest))
        if (cover != null) BackdropImage(cover, Modifier.matchParentSize())
        Box(Modifier.matchParentSize().background(veil(MaterialTheme.colorScheme.background)))
        FeaturedPanel(
            style = style,
            fill = LocalGatunoColors.current.contextMenuBg,
            cover = {
                BookCover(cover, ImageStyle.sized(style.cover, ImageCorners.Large), Modifier.cardCover(spot))
            },
            texts = { SlideTexts(featured, style, openingFrom(spot, cover, onRead), it) },
        )
    }
}

private fun veil(page: Color): Brush =
    Brush.verticalGradient(
        0f to page.copy(alpha = VEIL_TOP),
        VEIL_MIDDLE_AT to page.copy(alpha = VEIL_MIDDLE),
        1f to page,
    )

@Composable
private fun SlideTexts(
    featured: FeaturedBook,
    style: FeaturedPanelStyle,
    onRead: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val description = featured.book.description
    TextColumn(style, modifier) {
        SlideTitle(featured, style)
        if (!description.isNullOrBlank()) {
            Text(
                text = description,
                style = MaterialTheme.typography.bodyMedium,
                color = LocalGatunoColors.current.textSecondary,
                textAlign = style.textAlign(),
                overflow = TextOverflow.Ellipsis,
                maxLines = style.descriptionLines,
            )
        }
        AppButton(ButtonLabel(stringResource(R.string.home_home_featured_read_now)), onRead)
    }
}

@Composable
private fun SlideTitle(
    featured: FeaturedBook,
    style: FeaturedPanelStyle,
) {
    val title = featured.book.title
    val spoken = stringResource(R.string.home_home_featured_slide, featured.position, featured.count, title)
    Text(
        text = title,
        modifier =
            Modifier.semantics {
                heading()
                contentDescription = spoken
            },
        style = MaterialTheme.typography.headlineSmall,
        color = MaterialTheme.colorScheme.onSurface,
        textAlign = style.textAlign(),
        overflow = TextOverflow.Ellipsis,
        maxLines = TITLE_LINES,
    )
}

@Composable
private fun TextColumn(
    style: FeaturedPanelStyle,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val stacked = style == FeaturedPanelStyle.Stacked
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(if (stacked) GatunoSpacing.md else GatunoSpacing.xl),
        horizontalAlignment = if (stacked) Alignment.CenterHorizontally else Alignment.Start,
    ) {
        content()
    }
}

private fun FeaturedPanelStyle.textAlign(): TextAlign =
    if (this == FeaturedPanelStyle.Stacked) TextAlign.Center else TextAlign.Start

/** The slide of the first load: the shape of the panel, and one "Loading" for a screen reader. */
@Composable
internal fun FeaturedSlideSkeleton(
    style: FeaturedPanelStyle,
    modifier: Modifier = Modifier,
) {
    val loading = stringResource(DesignR.string.common_loading)
    Box(
        modifier = modifier.fillMaxSize().clearAndSetSemantics { contentDescription = loading },
        contentAlignment = Alignment.Center,
    ) {
        FeaturedPanel(
            style = style,
            fill = Color.Transparent,
            cover = { Block(style.cover.width, style.cover.height, GatunoRadius.lg) },
            texts = { texts ->
                TextColumn(style, texts) {
                    SkeletonTextLine(width = style.texts * SHORT_LINE)
                    SkeletonTextLine(width = style.texts)
                    SkeletonTextLine(width = style.texts)
                    SkeletonTextLine(width = style.texts * SHORT_LINE)
                    Block(ButtonSize.first, ButtonSize.second, GatunoRadius.md)
                }
            },
        )
    }
}

@Composable
private fun Block(
    width: Dp,
    height: Dp,
    radius: Dp,
) {
    SkeletonBlock(width, height, Modifier.clip(RoundedCornerShape(radius)))
}
