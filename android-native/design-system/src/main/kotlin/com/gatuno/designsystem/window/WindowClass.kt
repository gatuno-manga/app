package com.gatuno.designsystem.window

import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import com.gatuno.designsystem.theme.GatunoSizes
import com.gatuno.designsystem.theme.GatunoSpacing

/** The size class of the window, by its width (DESIGN.md, "Window size classes and tablets"). */
enum class WindowClass {
    Compact,
    Medium,
    Expanded,
    ;

    /** The side padding of a page. */
    val edge: Dp get() = if (this == Compact) GatunoSpacing.lg else GatunoSpacing.x2l
}

/** The class of a window [width] wide. */
fun windowClassOf(width: Dp): WindowClass =
    when {
        width >= GatunoSizes.breakpointExpanded -> WindowClass.Expanded
        width >= GatunoSizes.breakpointMedium -> WindowClass.Medium
        else -> WindowClass.Compact
    }

/** The class of the window, not of the room beside the rail. */
@Composable
fun currentWindowClass(): WindowClass {
    val width = LocalWindowInfo.current.containerSize.width
    return windowClassOf(with(LocalDensity.current) { width.toDp() })
}
