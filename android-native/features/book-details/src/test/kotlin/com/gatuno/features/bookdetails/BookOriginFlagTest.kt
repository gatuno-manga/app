package com.gatuno.features.bookdetails

import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val Marked = hasContentDescription("Original language", substring = true)

/** The flag of the original language over the cover of a book ("book-origin-flag"). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BookOriginFlagTest {
    @get:Rule
    val rule = createComposeRule()

    private fun of(code: String?) = loaded(details().copy(book = Book.copy(originalLanguage = code)))

    private fun show(code: String?) = BookDetailsFixture(of(code)).also { it.show(rule) }

    @Test
    fun `a language with a flag is named for a screen reader`() {
        val fixture = show("ja-JP")
        rule.onNodeWithContentDescription("Original language: Japanese").assertExists()

        mapOf("ja" to "Japanese", "pt-BR" to "Portuguese", "en-US" to "English", "es-419" to "Spanish")
            .forEach { (code, name) ->
                fixture.state = of(code)
                rule.onNodeWithContentDescription("Original language: $name").assertExists()
            }
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp")
    fun `the name of the language is in the language of the app`() {
        show("ja-JP")

        rule.onNodeWithContentDescription("Idioma original: japonês").assertExists()
    }

    @Test
    fun `no flag is drawn for a language that is not known or has none`() {
        val fixture = show(null)
        rule.onNode(Marked).assertDoesNotExist()

        listOf("ko-KR", "zh-Hant", "pt-PT", "xx", "not a tag").forEach { code ->
            fixture.state = of(code)
            rule.onNode(Marked).assertDoesNotExist()
        }
    }

    @Test
    fun `the flag is small and at the foot of the cover, over nothing of the header`() {
        show("ja-JP")
        val flag = rule.onNode(Marked)
        flag.assertWidthIsEqualTo(28.dp).assertHeightIsEqualTo(20.dp)

        val bounds = flag.getBoundsInRoot()
        val title = rule.onNodeWithText("Red Blade").getBoundsInRoot()
        assertTrue("the flag is above the title", bounds.bottom < title.top)
        assertTrue("the flag is in the start half of the page", bounds.right < 390.dp / 2)
    }
}
