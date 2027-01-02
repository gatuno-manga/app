package com.gatuno.designsystem.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance

/** The themes with colours of their own: System stands for one of them. */
internal val OwnThemes = ThemeChoice.entries - ThemeChoice.System

/** WCAG AA for text. */
internal const val AA_TEXT = 4.5

/** The WCAG contrast of two opaque colours. */
internal fun contrast(
    first: Color,
    second: Color,
): Double {
    val lighter = maxOf(first.luminance(), second.luminance())
    val darker = minOf(first.luminance(), second.luminance())
    return (lighter + 0.05) / (darker + 0.05)
}
