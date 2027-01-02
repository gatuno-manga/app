package com.gatuno.designsystem.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import com.gatuno.designsystem.components.atoms.fieldErrorInk
import com.gatuno.designsystem.components.atoms.filledOverlay
import org.junit.Assert.assertEquals
import org.junit.Test

/** The alpha of the pressed and the focused state of a Material 3 control. */
private const val STATE_ALPHA = 0.1f

/**
 * The pairs of tokens that carry text stay at WCAG AA (4.5:1) in every theme. The values come from
 * the generated tokens, so a change in design.json that breaks a pair fails here.
 */
class ContrastTest {
    /** [pair] gives what is drawn and what is behind it, both opaque. */
    private fun assertReadable(pair: (ResolvedTheme) -> Pair<Color, Color>) {
        val failures =
            OwnThemes
                .associateWith { choice ->
                    val (content, fill) = pair(resolveTheme(choice, OsMode.Light))
                    contrast(content, fill)
                }.filterValues { it < AA_TEXT }
        assertEquals(emptyMap<ThemeChoice, Double>(), failures)
    }

    /** The content on `primary` with [overlay] over both, as Compose draws a state. */
    private fun assertReadableUnder(overlay: (ResolvedTheme) -> Color) =
        assertReadable {
            val (content, fill) = it.colorScheme.onPrimary to it.colorScheme.primary
            overlay(it).compositeOver(content) to overlay(it).compositeOver(fill)
        }

    private fun assertReadableOnContextMenu(content: (ResolvedTheme) -> Color) =
        assertReadable {
            content(it) to it.gatunoColors.contextMenuBg.compositeOver(it.colorScheme.surface)
        }

    /** SET-G1. */
    @Test
    fun `primary on the context menu background reaches AA in every theme`() =
        assertReadableOnContextMenu { it.colorScheme.primary }

    /** SET-G1. */
    @Test
    fun `danger on the context menu background reaches AA in every theme`() =
        assertReadableOnContextMenu { it.colorScheme.error }

    @Test
    fun `content on primary reaches AA in every theme`() =
        assertReadable { it.colorScheme.onPrimary to it.colorScheme.primary }

    /** The count on the bottom bar. */
    @Test
    fun `content on danger reaches AA in every theme`() =
        assertReadable { it.colorScheme.onPrimary to it.colorScheme.error }

    @Test
    fun `content on a pressed or focused filled control reaches AA in every theme`() =
        assertReadableUnder { it.gatunoColors.filledOverlay.copy(alpha = STATE_ALPHA) }

    /** The texts of a field with an error, on a page and in a dialog (#975). */
    @Test
    fun `the text of a field error reaches AA in every theme`() {
        assertReadable { fieldErrorInk(it.colorScheme) to it.colorScheme.background }
        assertReadable { fieldErrorInk(it.colorScheme) to it.colorScheme.surface }
    }

    /** The badge on the cover of a pressed card. */
    @Test
    fun `content on primary under the hover tint reaches AA in every theme`() =
        assertReadableUnder { it.gatunoColors.hover }
}
