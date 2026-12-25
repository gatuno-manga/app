package com.gatuno.features.browse

import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseLayout
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing

private val MinCardWidth = 160.dp
private val MinRowWidth = 320.dp

/** The size class of the window, by its width (DESIGN.md, "Window size classes and tablets"). */
internal enum class WindowClass {
    Compact,
    Medium,
    Expanded,
}

/** The class of a window [width] wide. */
internal fun windowClassOf(width: Dp): WindowClass =
    when {
        width >= GatunoSizes.breakpointExpanded -> WindowClass.Expanded
        width >= GatunoSizes.breakpointMedium -> WindowClass.Medium
        else -> WindowClass.Compact
    }

/** The class of the window, not of the room beside the rail. */
@Composable
internal fun currentWindowClass(): WindowClass {
    val width = LocalWindowInfo.current.containerSize.width
    return windowClassOf(with(LocalDensity.current) { width.toDp() })
}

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

/** The side padding of the page in a window of this class. */
internal val WindowClass.edge: Dp
    get() = if (this == WindowClass.Compact) GatunoSpacing.lg else GatunoSpacing.x2l
