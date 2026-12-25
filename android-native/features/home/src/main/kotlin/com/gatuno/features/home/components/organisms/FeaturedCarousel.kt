package com.gatuno.features.home.components.organisms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.HomeBook
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeVisibility
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.features.home.HomeLayout
import com.gatuno.features.home.components.CarouselHold
import com.gatuno.features.home.components.CarouselTimer
import com.gatuno.features.home.components.carouselMotion
import com.gatuno.features.home.components.molecules.CarouselIndicator
import com.gatuno.features.home.components.molecules.FeaturedBook
import com.gatuno.features.home.components.molecules.FeaturedPanelStyle
import com.gatuno.features.home.components.molecules.FeaturedSlide
import com.gatuno.features.home.components.molecules.FeaturedSlideSkeleton

private val CompactHeight = 620.dp
private val WideHeight = 360.dp

/** What the texts of a full panel take at font scale 100, which a larger scale multiplies. */
private val CompactTexts = 167.dp
private val WideTexts = 142.dp

/** The room the wide panel has beside its cover at font scale 100, before it must grow. */
private val WideSlack = 10.dp

/**
 * The featured section (`HOME-C2`): one slide per book, full bleed on a phone and between the page
 * edges from medium up, with the indicator over it. [CarouselTimer] advances it.
 */
@Composable
internal fun FeaturedCarousel(
    section: HomeSection,
    layout: HomeLayout,
    onRead: (HomeBook) -> Unit,
    modifier: Modifier = Modifier,
) {
    val style = if (layout.compact) FeaturedPanelStyle.Stacked else FeaturedPanelStyle.Beside
    val edges = if (layout.compact) Modifier else Modifier.padding(horizontal = layout.edge)
    Box(modifier.then(edges).fillMaxWidth().height(heroHeight(style))) {
        if (section.visibility == HomeVisibility.LOADING) {
            FeaturedSlideSkeleton(style)
        } else {
            Slides(section, style, onRead)
        }
    }
}

@Composable
private fun Slides(
    section: HomeSection,
    style: FeaturedPanelStyle,
    onRead: (HomeBook) -> Unit,
    modifier: Modifier = Modifier,
) {
    val books = section.books
    val pager = rememberPagerState { books.size }
    val hold = remember { CarouselHold() }
    CarouselTimer(pager, carouselMotion(hold))
    Box(hold.watching(modifier), contentAlignment = Alignment.BottomCenter) {
        // A refresh can shorten the list before the pager has measured again. The key keeps the slide
        // that shows on its book when a refresh moves it.
        HorizontalPager(pager, key = { books.getOrNull(it)?.bookId?.value ?: it }) { page ->
            books.getOrNull(page)?.let { book ->
                FeaturedSlide(FeaturedBook(book, page + 1, books.size), style, onRead = { onRead(book) })
            }
        }
        Indicator(pager)
    }
}

/** Reads the page here, so that a page change draws the dots again and not the slides. */
@Composable
private fun Indicator(
    pager: PagerState,
    modifier: Modifier = Modifier,
) {
    CarouselIndicator(pager.currentPage, pager.pageCount, modifier.padding(bottom = GatunoSpacing.xl))
}

/** The height of the design, and as much more as a larger font scale adds to the texts of a slide. */
@Composable
private fun heroHeight(style: FeaturedPanelStyle): Dp {
    val growth = (LocalDensity.current.fontScale - 1f).coerceAtLeast(0f)
    return when (style) {
        FeaturedPanelStyle.Stacked -> CompactHeight + CompactTexts * growth
        FeaturedPanelStyle.Beside -> WideHeight + (WideTexts * growth - WideSlack).coerceAtLeast(0.dp)
    }
}
