package com.gatuno.designsystem.components.molecules.reading

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelectable
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onRoot
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ReaderPalettes
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

/** The swatches show the colours the reader draws; a colour is not in the semantics, so this reads pixels. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ReadingThemePickerTest {
    @get:Rule
    val rule = createComposeRule()

    private var app by mutableStateOf(ThemeChoice.Light)
    private var appBackground = Color.Unspecified

    private fun show(around: @Composable (@Composable () -> Unit) -> Unit) {
        rule.setContent {
            GatunoTheme(app, false) {
                appBackground = MaterialTheme.colorScheme.background
                around { ReadingThemePicker(ReadingTheme.Cream, {}) }
            }
        }
    }

    private fun drawnBackground(theme: ReadingTheme): Color {
        rule.waitForIdle()
        val swatch = rule.onNode(isSelectable() and hasText(stringRes(theme.label))).fetchSemanticsNode().boundsInRoot
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()[swatch.center.x.toInt(), swatch.top.toInt() + INSIDE_PX]
    }

    private fun assertStandardFollowsTheApp() {
        for (choice in ThemeChoice.entries) {
            app = choice
            val drawn = drawnBackground(ReadingTheme.Standard)
            assertEquals(choice.name, appBackground, drawn)
        }
    }

    @Test
    fun the_standard_swatch_follows_the_app_theme_and_the_others_do_not() {
        show { it() }

        assertStandardFollowsTheApp()
        assertEquals(ReaderPalettes.Sepia.background, drawnBackground(ReadingTheme.Sepia))
        assertEquals(ReaderPalettes.AltoContraste.background, drawnBackground(ReadingTheme.HighContrast))
    }

    /** A sheet of the reader is drawn with the reader's colours: "Padrão" is still the app theme. */
    @Test
    fun the_standard_swatch_follows_the_app_theme_inside_a_reader_of_another_theme() {
        show { picker ->
            MaterialTheme(lightColorScheme(background = ReaderPalettes.Sepia.background), content = picker)
        }

        assertStandardFollowsTheApp()
    }

    private companion object {
        /** Below the border and above the sample text, at a density of 1. */
        const val INSIDE_PX = 5
    }
}
