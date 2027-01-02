package com.gatuno.features.reader

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import com.gatuno.designsystem.R as DesignR

/**
 * The large icon of the full-screen messages is seen in every reader theme, whatever the app theme
 * around it: 3:1, what WCAG asks of a graphic. The tint of an icon is not in the semantics, so this
 * reads the pixels above the title; it compares no image.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ReaderIconContrastTest {
    @get:Rule
    val rule = createComposeRule()

    private var appTheme by mutableStateOf(ThemeChoice.Light)
    private var readerTheme by mutableStateOf(ReaderTheme.STANDARD)
    private var expectedBackground = Color.Unspecified

    private fun drawn(): PixelMap {
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()
    }

    private fun ratio(
        first: Color,
        second: Color,
    ): Double {
        val lighter = maxOf(first.luminance(), second.luminance())
        val darker = minOf(first.luminance(), second.luminance())
        return (lighter + 0.05) / (darker + 0.05)
    }

    /** The contrast of what is drawn above [title], below the back arrow, with the background around it. */
    private fun iconContrast(title: String): Double {
        val text = rule.onNodeWithText(title).fetchSemanticsNode().boundsInRoot
        val pixels = drawn()
        val background = pixels[0, text.top.toInt()]
        assertEquals("$readerTheme in $appTheme", expectedBackground, background)
        val icon = (text.top.toInt() - ICON_AREA_PX) until text.top.toInt()
        val middle = pixels.width / 2
        return icon.maxOf { y ->
            (middle - ICON_AREA_PX..middle + ICON_AREA_PX).maxOf { x -> ratio(pixels[x, y], background) }
        }
    }

    private fun assertIconIsSeen(
        state: ReaderState,
        title: String,
    ) {
        rule.setContent {
            key(appTheme) {
                GatunoTheme(appTheme, false) {
                    expectedBackground = readerTheme.palette().background
                    val slots = ReaderSlots(document = { shown, _ -> DocumentPlaceholder(shown) {} })
                    ReaderFrame(state, readerTheme, ReaderActions({}, {}), slots)
                }
            }
        }
        val pairs = (ThemeChoice.entries - ThemeChoice.System).flatMap { app -> ReaderTheme.entries.map { app to it } }
        val failures =
            pairs.mapNotNull { (app, reader) ->
                appTheme = app
                readerTheme = reader
                rule.waitForIdle()
                val contrast = iconContrast(title)
                "$reader in $app: $contrast".takeIf { contrast < GRAPHIC_MINIMUM }
            }
        assertTrue(failures.toString(), failures.isEmpty())
    }

    @Test
    fun the_icon_of_the_offline_view_is_seen_in_every_reader_theme_and_app_theme() =
        assertIconIsSeen(ReaderState.Offline(stillOffline = 0u), stringRes(DesignR.string.offline_empty_title))

    @Test
    fun the_icon_of_the_document_placeholder_is_seen_in_every_reader_theme_and_app_theme() =
        assertIconIsSeen(
            ReaderState.Loaded(chapter(ReaderContentType.DOCUMENT)),
            stringRes(R.string.reader_reading_deferred_document_message),
        )

    private var label = Color.Unspecified
    private var accent = Color.Unspecified
    private var ofTheApp = Color.Unspecified

    /** The frame of a chapter, whose content notes the colours a button has there. */
    private fun showColoursOfAButton() =
        rule.setContent {
            key(appTheme) {
                GatunoTheme(appTheme, false) {
                    ofTheApp = MaterialTheme.colorScheme.onPrimary
                    val slot: @Composable (ReaderChapter, ReaderContentEvents) -> Unit = { _, _ ->
                        label = MaterialTheme.colorScheme.onPrimary
                        accent = MaterialTheme.colorScheme.primary
                    }
                    val state = ReaderState.Loaded(chapter(ReaderContentType.DOCUMENT))
                    ReaderFrame(state, readerTheme, ReaderActions({}, {}), ReaderSlots(document = slot))
                }
            }
        }

    /** Standard is the app theme, buttons and all; the others have to be read. */
    private fun isRead() =
        if (readerTheme == ReaderTheme.STANDARD) label == ofTheApp else ratio(label, accent) >= TEXT_MINIMUM

    @Test
    fun the_label_of_a_button_is_read_on_the_accent_of_every_reader_theme() {
        showColoursOfAButton()
        val pairs = (ThemeChoice.entries - ThemeChoice.System).flatMap { app -> ReaderTheme.entries.map { app to it } }

        val failures =
            pairs.filterNot { (app, reader) ->
                appTheme = app
                readerTheme = reader
                rule.waitForIdle()
                isRead()
            }

        assertEquals(emptyList<Pair<ThemeChoice, ReaderTheme>>(), failures)
    }

    private companion object {
        const val TEXT_MINIMUM = 4.5
        const val GRAPHIC_MINIMUM = 3.0

        /** Half the smaller icon and more, at a density of 1: the icon is right above the title. */
        const val ICON_AREA_PX = 40
    }
}
