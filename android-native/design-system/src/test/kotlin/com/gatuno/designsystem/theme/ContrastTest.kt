package com.gatuno.designsystem.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * SET-G1: primary and danger action text on the context menu surface stay at WCAG AA (4.5:1)
 * in every theme. The values come from the generated tokens, fixed in design.json by #387.
 */
class ContrastTest {
    private val minimum = 4.5

    private fun ratio(
        first: Color,
        second: Color,
    ): Double {
        val lighter = maxOf(first.luminance(), second.luminance())
        val darker = minOf(first.luminance(), second.luminance())
        return (lighter + 0.05) / (darker + 0.05)
    }

    private fun failures(foreground: (ResolvedTheme) -> Color): List<String> =
        ThemeChoice.entries
            .filter { it != ThemeChoice.System }
            .mapNotNull { choice ->
                val theme = resolveTheme(choice, OsMode.Light)
                val surface = theme.gatunoColors.contextMenuBg.compositeOver(theme.colorScheme.surface)
                val value = ratio(foreground(theme).compositeOver(surface), surface)
                "$choice: $value".takeIf { value < minimum }
            }

    @Test
    fun `primary on the context menu background reaches AA in every theme`() {
        assertTrue(failures { it.colorScheme.primary }.toString(), failures { it.colorScheme.primary }.isEmpty())
    }

    @Test
    fun `danger on the context menu background reaches AA in every theme`() {
        assertTrue(failures { it.colorScheme.error }.toString(), failures { it.colorScheme.error }.isEmpty())
    }
}
