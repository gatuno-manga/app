package com.gatuno.features.browse

import androidx.compose.runtime.Immutable
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseLayout
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.designsystem.theme.GatunoSpacing
import com.gatuno.designsystem.window.WindowClass

private val MinCardWidth = 160.dp
private val MinRowWidth = 320.dp

/**
 * How the books are laid out: [window] is the class of the window, [content] the width the page has
 * beside the rail and [mode] the layout the person chose.
 *
 * Below medium width the grid and the covers have the [chosen] columns (`BOOK-C8`); from there, and
 * in the list at every width, as many as fit the smallest card.
 */
@Immutable
internal data class BooksLayout(
    val window: WindowClass,
    val content: Dp,
    val mode: BrowseLayoutMode,
    val chosen: Int,
) {
    constructor(window: WindowClass, content: Dp, layout: BrowseLayout) :
        this(window, content, layout.mode, layout.columns.toInt())

    /** The side padding of the page. */
    val edge: Dp get() = window.edge

    private val room: Dp get() = content - edge * 2

    val columns: Int
        get() =
            when {
                mode == BrowseLayoutMode.ROWS -> fitting(MinRowWidth)
                window == WindowClass.Compact -> chosen.coerceAtLeast(1)
                else -> fitting(MinCardWidth)
            }

    /** The width of one card, cover or row. */
    val cell: Dp get() = (room - Gap * (columns - 1)) / columns

    private fun fitting(smallest: Dp): Int = ((room + Gap) / (smallest + Gap)).toInt().coerceAtLeast(1)

    companion object {
        /** The space between two books, both ways. */
        val Gap: Dp = GatunoSpacing.lg
    }
}
