package com.gatuno.designsystem.components.atoms

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.LocalRippleConfiguration
import androidx.compose.material3.RippleConfiguration
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.graphics.Color
import com.gatuno.designsystem.theme.GatunoColors
import com.gatuno.designsystem.theme.LocalGatunoColors

/** The dark hue drawn over a pressed or focused control that is filled with `primary`. */
internal val GatunoColors.filledOverlay: Color
    get() = overlay.copy(alpha = 1f)

/**
 * Draws the pressed and the focused state of [control], a control filled with `primary`, with a dark
 * overlay. Material takes the colour of the label, which is light in the Light theme: there it
 * brings the fill closer to the label, below 4.5:1 (#968).
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun FilledOverlay(control: @Composable () -> Unit) {
    val overlay = RippleConfiguration(LocalGatunoColors.current.filledOverlay)
    CompositionLocalProvider(LocalRippleConfiguration provides overlay, content = control)
}
