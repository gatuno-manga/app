package com.gatuno.features.bookdetails.components.templates

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.onConsumedWindowInsetsChanged
import androidx.compose.foundation.layout.statusBars
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.window.WindowClass
import com.gatuno.designsystem.window.currentWindowClass

private val BarHeight = 64.dp
internal val NoRoom = 0.dp

/**
 * The room the page leaves for the top bar and at its end. The shell takes the inset of the status bar
 * away while its offline banner is under it, so the page asks what is left of it.
 */
@Stable
internal class PageRoom {
    private var consumed by mutableStateOf(WindowInsets(0))

    /** Goes on the page. */
    val follow: Modifier = Modifier.onConsumedWindowInsetsChanged { consumed = it }

    /** The top bar with a title of one line, and the status bar over it. */
    @Composable
    fun bar(): Dp {
        val status = WindowInsets.statusBars.exclude(consumed)
        return with(LocalDensity.current) { status.getTop(this).toDp() } + BarHeight
    }

    /** The gesture area, which the bottom bar of the shell takes on a phone. */
    @Composable
    fun bottom(): Dp {
        if (currentWindowClass() == WindowClass.Compact) return NoRoom
        val gestures = WindowInsets.navigationBars
        return with(LocalDensity.current) { gestures.getBottom(this).toDp() }
    }
}

@Composable
internal fun rememberPageRoom(): PageRoom = remember { PageRoom() }
