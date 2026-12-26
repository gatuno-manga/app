package com.gatuno.designsystem.components.molecules

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.OsMode
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.designsystem.theme.resolveTheme
import com.gatuno.testing.assertWhole
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val group = SemanticsMatcher.keyIsDefined(SemanticsProperties.SelectableGroup)
private val names = listOf("Sistema", "Claro", "Escuro", "Preto absoluto", "Dracula", "Ardósia")

/** The swatches of the app themes (`SET-C1`, `SET-A1`, `SET-G2`). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ThemePickerTest {
    @get:Rule
    val rule = createComposeRule()

    private var current by mutableStateOf(ThemeChoice.System)
    private val chosen = mutableListOf<ThemeChoice>()

    private fun show() {
        rule.setContent {
            GatunoTheme(current, systemInDarkTheme = true) {
                ThemePicker("Tema", { names[it.ordinal] }, current, {
                    chosen +=
                        it
                })
            }
        }
        rule.waitForIdle()
    }

    private fun swatch(theme: ThemeChoice) = rule.onNode(radio and hasText(names[theme.ordinal]))

    /**
     * The colour of the preview near its [side] edge, where nothing is drawn over the background.
     * `captureToImage` waits for a frame that Robolectric never draws.
     */
    private fun ground(
        theme: ThemeChoice,
        side: Float,
    ): Color {
        val bounds = swatch(theme).fetchSemanticsNode().boundsInRoot
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return Color(bitmap.getPixel((bounds.left + bounds.width * side).toInt(), bounds.top.toInt() + GROUND_Y))
    }

    @Test
    fun the_themes_are_one_radio_group_with_a_name_and_one_choice() {
        show()
        rule.onAllNodes(group and hasContentDescription("Tema")).assertCountEquals(1)
        rule.onAllNodes(radio).assertCountEquals(6)
        ThemeChoice.entries.forEach { theme ->
            rule.runOnIdle { current = theme }
            swatch(theme).assertIsSelected()
            rule
                .onAllNodes(SemanticsMatcher.expectValue(SemanticsProperties.Selected, true))
                .assertCountEquals(1)
        }
    }

    @Test
    fun a_tap_asks_for_the_theme_and_the_selection_waits_for_the_value() {
        show()
        swatch(ThemeChoice.Dracula).performClick()
        swatch(ThemeChoice.System).performClick()
        assertEquals(listOf(ThemeChoice.Dracula, ThemeChoice.System), chosen)
        swatch(ThemeChoice.System).assertIsSelected()
    }

    @Test
    fun each_swatch_has_the_colours_of_its_own_theme_under_every_theme() {
        show()
        for (app in ThemeChoice.entries) {
            rule.runOnIdle { current = app }
            rule.waitForIdle()
            for (theme in ThemeChoice.entries - ThemeChoice.System) {
                val expected = resolveTheme(theme, OsMode.Light).colorScheme.background
                assertEquals("$theme under $app", expected, ground(theme, LEFT))
            }
            val light = resolveTheme(ThemeChoice.Light, OsMode.Light).colorScheme.background
            val dark = resolveTheme(ThemeChoice.Dark, OsMode.Light).colorScheme.background
            assertEquals(light to dark, ground(ThemeChoice.System, LEFT) to ground(ThemeChoice.System, RIGHT))
        }
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp", fontScale = 2f)
    fun with_a_large_font_no_name_is_broken() {
        show()
        names.forEach(rule::assertWhole)
    }

    private companion object {
        const val GROUND_Y = 60
        const val LEFT = 0.05f
        const val RIGHT = 0.95f
    }
}
