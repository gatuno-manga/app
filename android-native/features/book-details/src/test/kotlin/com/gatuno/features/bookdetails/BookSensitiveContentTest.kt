package com.gatuno.features.bookdetails

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import com.gatuno.core.ffi.BookDetailsBook
import com.gatuno.designsystem.theme.GatunoColors
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.LocalGatunoColors
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.features.bookdetails.components.atoms.BookTag
import com.gatuno.features.bookdetails.components.atoms.TagTone
import com.gatuno.features.bookdetails.components.molecules.BookAbout
import com.gatuno.testing.assertWhole
import com.gatuno.testing.layoutOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Inside a pill, between its border and its text, in pixels of the 1x test screen. */
private const val INSIDE = 7

/** The rounding of a translucent colour over another. */
private const val ROUNDING = 0.01f

private val Themes = ThemeChoice.entries - ThemeChoice.System

/** The sensitive content of a book: the purple tags before the others (#937). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w390dp-h844dp")
class BookSensitiveContentTest {
    @get:Rule
    val rule = createComposeRule()

    private var theme by mutableStateOf(ThemeChoice.Light)
    private lateinit var colors: GatunoColors
    private var page = Color.Unspecified
    private var text = Color.Unspecified

    private val gory = Book.copy(sensitiveContent = listOf("Ecchi", "Gore"))

    private fun open(book: BookDetailsBook) = BookDetailsFixture(loaded(details().copy(book = book))).show(rule)

    private fun inTheme(content: @Composable () -> Unit) =
        rule.setContent {
            key(theme) {
                GatunoTheme(theme, false) {
                    val own = LocalGatunoColors.current
                    val scheme = MaterialTheme.colorScheme
                    SideEffect {
                        colors = own
                        page = scheme.background
                        text = scheme.onSurface
                    }
                    Box(Modifier.background(scheme.background)) { content() }
                }
            }
        }

    private fun show(next: ThemeChoice) {
        theme = next
        rule.waitForIdle()
    }

    /** `captureToImage` waits for a frame that Robolectric never draws. */
    private fun drawn(): PixelMap {
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()
    }

    private fun assertColor(
        message: String,
        expected: Color,
        actual: Color,
    ) {
        val near =
            listOf(expected.red - actual.red, expected.green - actual.green, expected.blue - actual.blue)
                .all { it in -ROUNDING..ROUNDING }
        assertTrue("$message: $expected, not $actual", near)
    }

    @Test
    fun `the page says which tags are sensitive content, before the others`() {
        open(gory)

        rule.onNodeWithContentDescription("Sensitive content: Ecchi, Gore. Tags: Action, Samurai").assertExists()
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp")
    fun `it says so in Portuguese`() {
        open(gory)

        rule.onNodeWithContentDescription("Conteúdo sensível: Ecchi, Gore. Tags: Action, Samurai").assertExists()
    }

    @Test
    fun `a book with sensitive content and nothing else to say has its tags`() {
        open(gory.copy(tags = emptyList(), description = null))

        rule.onNodeWithContentDescription("Sensitive content: Ecchi, Gore").assertExists()
    }

    @Test
    fun `a book with none and one of which it is not known say nothing of it`() {
        for (names in listOf<List<String>?>(emptyList(), null)) {
            assertEquals(Book.texts(), Book.copy(sensitiveContent = names).texts())
        }
        open(Book.copy(sensitiveContent = null))

        rule.onNodeWithContentDescription("Tags: Action, Samurai").assertExists()
        rule.onNode(hasContentDescription("Sensitive", substring = true)).assertDoesNotExist()
    }

    @Test
    fun `in every theme the first tags are purple and the others neutral`() {
        // One tag of each kind: the first pill starts at the left edge and the last one ends the row.
        val book = gory.copy(sensitiveContent = listOf("Gore"), tags = Book.tags.take(1), description = null)
        inTheme { BookAbout(book.texts()) }
        assertEquals(5, Themes.size)
        for (choice in Themes) {
            show(choice)
            val row = rule.onNodeWithContentDescription("Sensitive content: Gore. Tags: Action")
            val bounds = row.getUnclippedBoundsInRoot()
            val middle = ((bounds.top + bounds.bottom) / 2).value.toInt()
            val pixels = drawn()
            val end = (0 until pixels.width).last { pixels[it, middle] != pixels[pixels.width - 1, 0] }

            assertColor("$choice first", colors.badgeSensitiveBg.compositeOver(page), pixels[INSIDE, middle])
            assertColor("$choice last", colors.hover.compositeOver(page), pixels[end - INSIDE, middle])
        }
    }

    @Test
    fun `in every theme the text of a sensitive tag has its own colour`() {
        inTheme {
            Column {
                BookTag("Gore", tone = TagTone.Sensitive)
                BookTag("Action")
            }
        }
        for (choice in Themes) {
            show(choice)
            assertEquals(
                "$choice",
                colors.badgeSensitiveText,
                rule
                    .layoutOf("Gore")
                    .layoutInput.style.color,
            )
            assertEquals(
                "$choice",
                text,
                rule
                    .layoutOf("Action")
                    .layoutInput.style.color,
            )
        }
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp")
    fun `at font scale 2 a long name is whole and stays inside the page`() {
        RuntimeEnvironment.setFontScale(2f)
        val name = "Graphic violence against animals"
        inTheme { BookTag(name, tone = TagTone.Sensitive) }

        rule.assertWhole(name)
        val bounds = rule.onNodeWithText(name).getUnclippedBoundsInRoot()
        assertTrue("$bounds", bounds.right.value <= 320f)
    }
}
