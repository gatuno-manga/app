package com.gatuno.features.bookdetails

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsGroup
import com.gatuno.core.ffi.BookDetailsGroupPick
import com.gatuno.core.ffi.BookDetailsLanguage
import com.gatuno.core.ffi.BookDetailsPhase
import com.gatuno.core.ffi.BookDetailsReadCount
import com.gatuno.core.ffi.BookDetailsSelection
import com.gatuno.core.ffi.BookDetailsStrip
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.Locale

private val Languages = listOf(BookDetailsLanguage("pt-BR", 3u), BookDetailsLanguage("en", 2u))

private fun head(pick: BookDetailsGroupPick = BookDetailsGroupPick.UNPICKED) =
    BookDetailsGroup.Head(listOf("en", "pt-BR"), pick)

/** Chapter 2 in two languages, the Portuguese one without a title, then chapter 1 alone. */
private fun grouped(pick: BookDetailsGroupPick = BookDetailsGroupPick.UNPICKED): BookDetailsContent =
    details(
        listOf(
            chapter(2).copy(languageCode = "en", title = "The cut", group = head(pick)),
            chapter(3).copy(index = 2.0, title = null, group = BookDetailsGroup.Member),
            chapter(1),
        ),
    ).copy(languages = Languages)

private fun strip() =
    BookDetailsStrip(
        downloaded = 1u,
        total = 2u,
        sizeBytes = 10uL,
        phase = BookDetailsPhase.Done,
        filesFinished = 0u,
        filesPlanned = 0u,
        action = null,
    )

/** The groups of a number in several languages and the language filter (#1044), on a phone. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h1400dp")
class ChapterLanguagesScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(content: BookDetailsContent) = BookDetailsFixture(loaded(content)).also { it.show(rule) }

    private val groupSaid = "Chapter 2, 2 languages: English, Portuguese (Brazil)"

    private fun BookDetailsFixture.sent(name: String) =
        screen.script.commands
            .filter { it.name == name }
            .map { it.arguments }

    private val toggled = SemanticsMatcher.keyIsDefined(SemanticsProperties.ToggleableState)

    @Test
    fun `a number in several languages is a heading with its languages over a row for each`() {
        show(grouped())

        rule.onNodeWithContentDescription(groupSaid).assert(isHeading())
        // A row of a group says its title and language; one without a title, the language.
        rule.onNodeWithContentDescription("The cut, English", useUnmergedTree = true).assertExists()
        rule.onNodeWithText("Portuguese (Brazil)").assertIsDisplayed()
        // A number in one language is the plain row of before.
        rule.onNodeWithText("Chapter 1 - Part 1").assertIsDisplayed()
        rule.onNodeWithContentDescription("Not downloaded, Chapter 2, English").assertExists()
    }

    @Test
    fun `a book in one language offers no filter`() {
        show(details())

        rule.onAllNodesWithText(text(R.string.book_details_language_all)).assertCountEquals(0)
    }

    @Test
    fun `the filter opens the languages with their chapters and sends the choice`() {
        val book = show(grouped())

        rule.onNodeWithText(text(R.string.book_details_language_all)).performClick()
        rule.onNodeWithText(text(R.string.book_details_language_every)).assertIsSelected()
        rule.onNodeWithText("Portuguese (Brazil) · 3 chapters").assertIsDisplayed()
        rule.onNodeWithText("English · 2 chapters").performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>("en")), book.sent("setLanguage"))
    }

    @Test
    fun `every language is chosen again from the sheet`() {
        val book = show(grouped().copy(language = "en"))

        rule.onNodeWithText("Language: English").performClick()
        rule.onNodeWithText("English · 2 chapters").assertIsSelected()
        rule.onNodeWithText(text(R.string.book_details_language_every)).performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(null)), book.sent("setLanguage"))
    }

    @Test
    fun `with a language the count, the summary and the options name it`() {
        val content = grouped()
        show(
            content.copy(
                language = "en",
                readLanguage = "en",
                read = BookDetailsReadCount(1u, 2u),
                downloads = NoDownloads.copy(strip = strip()),
            ),
        )

        rule.onNodeWithContentDescription("1 of 2 chapters read in English").assertExists()
        rule.onNodeWithText("1 of 2 chapters in English downloaded").assertIsDisplayed()

        rule.onNodeWithContentDescription(text(R.string.book_details_books_more_options)).performClick()
        rule.onNodeWithText("Download all in English").assertExists()
        rule.onNodeWithText("Only the 2 chapters of the chosen language").assertExists()
        rule.onNodeWithText("Only what comes out in English").assertExists()
    }

    @Test
    fun `without a filter the count names the language it is of`() {
        show(grouped().copy(readLanguage = "pt-BR", read = BookDetailsReadCount(1u, 3u)))

        // The language alone, as no other of the book is Portuguese.
        rule.onNodeWithContentDescription("1 of 3 chapters read in Portuguese").assertExists()
    }

    @Test
    fun `while chapters are picked the heading is the checkbox of its group and the filter is hidden`() {
        val selection = BookDetailsSelection(1u, 1u, 0u, 0u, 0u, null)
        val book =
            show(
                grouped(BookDetailsGroupPick.MIXED)
                    .copy(downloads = NoDownloads.copy(selection = selection)),
            )

        val heading = hasContentDescription(groupSaid)
        rule.onNode(heading and toggled).assert(
            SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, ToggleableState.Indeterminate),
        )
        rule.onAllNodesWithText(text(R.string.book_details_language_all)).assertCountEquals(0)
        rule.onNode(heading).performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(chapterId(2))), book.sent("toggleGroup"))
    }

    @Test
    fun `a language the app does not know shows its code`() {
        show(
            details(
                listOf(
                    chapter(2).copy(
                        languageCode = "xx",
                        title = null,
                        group = BookDetailsGroup.Head(listOf("xx", "en"), BookDetailsGroupPick.UNPICKED),
                    ),
                    chapter(3).copy(index = 2.0, languageCode = "en", group = BookDetailsGroup.Member),
                ),
            ),
        )

        rule.onNodeWithText("xx").assertExists()
        rule.onNodeWithContentDescription("Chapter 2, 2 languages: xx, English").assertExists()
    }

    @Test
    fun `the options of a row of a group say the chapter and the language`() {
        val done = grouped().chapters.first().with(BookDetailsDownload.Done)
        show(grouped().copy(chapters = listOf(done) + grouped().chapters.drop(1)))

        rule.onNodeWithContentDescription("Downloaded, Chapter 2, English").performClick()
        rule.waitForIdle()

        rule.onNodeWithText("Chapter 2, English").assert(isHeading())
    }

    @Test
    fun `a group with nothing to pick is disabled while chapters are picked`() {
        val selection = BookDetailsSelection(0u, 0u, 0u, 0u, 0u, null)
        show(
            grouped(BookDetailsGroupPick.UNAVAILABLE)
                .copy(downloads = NoDownloads.copy(selection = selection)),
        )

        rule.onNodeWithContentDescription(groupSaid).assertIsNotEnabled()
        rule.onNode(hasContentDescription(groupSaid) and toggled).assertDoesNotExist()
    }

    @Test
    fun `a language is named with its country only when the book has another of it`() {
        val english = Locale.ENGLISH

        assertEquals("English", languageInSentence("en-US", listOf("en-US", "pt-BR"), english))
        assertEquals(
            "English (United Kingdom)",
            languageInSentence("en-GB", listOf("en-US", "en-GB"), english),
        )
    }
}
