package com.gatuno.designsystem.theme

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private const val TEXT_MINIMUM = 4.5
private const val GRAPHIC_MINIMUM = 3.0

/** The reading theme "Padrão" over the five app themes (`READ-C17`). */
class StandardReaderPaletteTest {
    private val palettes =
        (ThemeChoice.entries - ThemeChoice.System).associateWith {
            resolveTheme(it, OsMode.Light).standardReaderPalette()
        }

    private fun ratio(
        foreground: Color,
        background: Color,
    ): Double {
        val drawn = foreground.compositeOver(background).luminance()
        val behind = background.luminance()
        return (maxOf(drawn, behind) + 0.05) / (minOf(drawn, behind) + 0.05)
    }

    private fun assertReaches(
        minimum: Double,
        colour: (ReaderPalette) -> Color,
        grounds: (ReaderPalette) -> List<Color>,
    ) {
        val failures =
            palettes.flatMap { (choice, palette) ->
                grounds(palette)
                    .map { ratio(colour(palette), it) }
                    .filter { it < minimum }
                    .map { "$choice: $it" }
            }
        assertTrue(failures.toString(), failures.isEmpty())
    }

    private val pages = { palette: ReaderPalette -> listOf(palette.background, palette.surface) }

    @Test
    fun `the text reaches AA on the page, the surface and a highlight`() {
        assertReaches(TEXT_MINIMUM, ReaderPalette::text) {
            pages(it) + it.highlight.compositeOver(it.background)
        }
    }

    @Test
    fun `the soft text reaches AA on the page and the surface`() =
        assertReaches(TEXT_MINIMUM, ReaderPalette::textSoft, pages)

    @Test
    fun `the accent is seen as a graphic on the page and the surface`() =
        assertReaches(GRAPHIC_MINIMUM, ReaderPalette::accent, pages)

    @Test
    fun `each app theme has its own palette with its own background`() {
        assertEquals(palettes.size, palettes.values.toSet().size)
        palettes.forEach { (choice, palette) ->
            assertEquals(resolveTheme(choice, OsMode.Light).colorScheme.background, palette.background)
        }
    }

    /** The Figma mode draws the reader under Dark; only its soft text differs, which fails on Light. */
    @Test
    fun `the Figma mode is the palette of Dark but for the soft text`() {
        val dark = palettes.getValue(ThemeChoice.Dark)
        assertEquals(ReaderPalettes.Padrao, dark.copy(textSoft = ReaderPalettes.Padrao.textSoft))
    }
}
