package com.gatuno.features.browse

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.unit.Dp
import kotlin.math.roundToInt

/**
 * How much of the page the keyboard or the gesture area covers. The bottom bar of the shell is
 * under the page on a phone and takes no inset away, so a plain inset padding would count it twice.
 */
@Stable
internal class PageBottom {
    private var edge by mutableIntStateOf(UNKNOWN)

    /** Goes on the page: it reads where the page ends in the window. */
    val follow: Modifier = Modifier.onGloballyPositioned { edge = it.boundsInWindow().bottom.roundToInt() }

    @Composable
    fun covered(): Dp {
        val density = LocalDensity.current
        val inset = WindowInsets.navigationBars.union(WindowInsets.ime).getBottom(density)
        val under = if (edge == UNKNOWN) inset else LocalWindowInfo.current.containerSize.height - edge
        return with(density) { (inset - under).coerceAtLeast(0).toDp() }
    }

    private companion object {
        const val UNKNOWN = -1
    }
}
