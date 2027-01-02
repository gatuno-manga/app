package com.gatuno.designsystem.components.templates

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.exclude
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.findRootCoordinates
import androidx.compose.ui.layout.onPlaced

/**
 * Room for the keyboard and the gesture bar. The shell can have its own bar under the page, so the
 * page gives up only what they cover of it, not their whole height.
 */
@Composable
fun Modifier.aboveKeyboard(): Modifier {
    var under by remember { mutableIntStateOf(0) }
    val covered = WindowInsets.safeDrawing.only(WindowInsetsSides.Bottom)
    return onPlaced { page ->
        val window = page.findRootCoordinates()
        under = window.size.height - window.localPositionOf(page).y.toInt() - page.size.height
    }.windowInsetsPadding(covered.exclude(WindowInsets(bottom = under)))
}
