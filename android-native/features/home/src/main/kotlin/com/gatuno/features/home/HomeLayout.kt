package com.gatuno.features.home

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.asPaddingValues
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass

private val CompactCardWidth = 140.dp
private const val COMPACT_SKELETONS = 3
private const val MEDIUM_CARDS = 4
private const val EXPANDED_CARDS = 6

/**
 * The room the page leaves at its end: beside the rail it reaches the gesture area, and over the
 * bottom bar the bar has taken it.
 */
@Composable
internal fun bottomInset(window: WindowClass): Dp =
    if (window == WindowClass.Compact) {
        0.dp
    } else {
        WindowInsets.navigationBars.asPaddingValues().calculateBottomPadding()
    }

/**
 * What the width changes in the home: [window] is the class of the window and [content] the width
 * the page has beside the rail (DESIGN.md, "Home states (#440)").
 */
@Immutable
internal data class HomeLayout(
    val window: WindowClass,
    val content: Dp,
) {
    val compact: Boolean get() = window == WindowClass.Compact

    /** The side padding of everything but the compact carousel, which is full bleed. */
    val edge: Dp get() = window.edge

    /** The space between two cards of a row. */
    val cardGap: Dp get() = if (compact) GatunoSpacing.md else GatunoSpacing.lg

    /** How many cards fill the row from medium up, and how many skeletons a loading row draws. */
    val cards: Int
        get() =
            when (window) {
                WindowClass.Compact -> COMPACT_SKELETONS
                WindowClass.Medium -> MEDIUM_CARDS
                WindowClass.Expanded -> EXPANDED_CARDS
            }

    /** Fixed on a phone; from medium up as wide as lets [cards] of them fill the row (`HOME-C9`). */
    val cardWidth: Dp
        get() = if (compact) CompactCardWidth else (content - edge * 2 - cardGap * (cards - 1)) / cards
}
