package com.gatuno.features.reader

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderChapterName
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderScanGroup
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private val NAMED = ReaderChapterName(NEXT, "The north gate", "13")

/** What the panel at the end of a chapter says and does (`READ-C32`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class EndPanelTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private var nexts = 0
    private val books = mutableListOf<BookId>()

    private fun show(chapter: ReaderChapter) {
        val actions = ReaderActions(onRetry = {}, onBack = {}, onNext = { nexts++ }, onBackToBook = { books += it })
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                Column(Modifier.verticalScroll(rememberScrollState())) { EndPanel(chapter, actions) }
            }
        }
    }

    private fun chapter(
        next: ReaderNeighbour = ReaderNeighbour.Available(NEXT),
        name: ReaderChapterName? = NAMED,
    ) = between().copy(next = next, nextName = name, title = "The city")

    /** The texts of the panel in the order a screen reader meets them. */
    private fun read(): List<String> {
        val found = mutableListOf<String>()

        fun walk(node: SemanticsNode) {
            node.config.getOrNull(SemanticsProperties.Text)?.forEach { found += it.text }
            node.children.forEach(::walk)
        }
        walk(rule.onNodeWithTag(END_TAG, useUnmergedTree = true).fetchSemanticsNode())
        return found
    }

    private fun button(id: Int) = rule.onNodeWithText(stringRes(id))

    @Test
    fun it_names_the_chapter_that_ends_its_credits_and_the_next_one_in_that_order() {
        show(chapter().copy(scanGroups = listOf(ReaderScanGroup("Kitsune", null))))

        assertEquals(
            listOf(
                stringRes(R.string.reader_end_title),
                "The city",
                stringRes(R.string.reader_credits_title),
                "Kitsune",
                stringRes(R.string.reader_end_up_next),
                "The north gate",
                stringRes(R.string.reader_end_next),
                stringRes(R.string.reader_end_back),
            ),
            read(),
        )
    }

    @Test
    fun the_next_button_is_next_of_the_bar_and_the_other_goes_to_the_book() {
        show(chapter())

        button(R.string.reader_end_next).assertIsEnabled().performClick()
        button(R.string.reader_end_back).performClick()

        assertEquals(1, nexts)
        assertEquals(listOf(chapter().bookId), books)
    }

    @Test
    fun a_next_chapter_with_no_title_is_named_by_its_number() {
        show(chapter(name = NAMED.copy(title = null)))

        val numbered =
            ApplicationProvider
                .getApplicationContext<android.content.Context>()
                .getString(R.string.reader_reading_chapter_number, "13")
        rule.onNodeWithText(numbered).assertIsDisplayed()
    }

    @Test
    fun with_no_saved_name_the_button_stands_alone() {
        show(chapter(name = null))

        rule.onNodeWithText(stringRes(R.string.reader_end_up_next)).assertDoesNotExist()
        button(R.string.reader_end_next).assertIsEnabled()
    }

    @Test
    fun a_name_of_another_chapter_is_not_shown() {
        show(chapter(name = NAMED.copy(chapterId = PREVIOUS)))

        rule.onNodeWithText("The north gate").assertDoesNotExist()
    }

    @Test
    fun a_next_chapter_that_cannot_be_opened_offline_says_so_and_takes_no_tap() {
        show(chapter(next = ReaderNeighbour.NotDownloaded(NEXT)))

        rule.onNodeWithText("The north gate").assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.reader_end_not_downloaded)).assertIsDisplayed()
        button(R.string.reader_end_next).assertIsNotEnabled().performClick()
        button(R.string.reader_end_back).performClick()
        assertEquals(0, nexts)
        assertEquals(1, books.size)
    }

    @Test
    fun with_no_next_chapter_it_says_so_and_offers_the_book() {
        show(chapter(next = ReaderNeighbour.None))

        rule.onNodeWithText(stringRes(R.string.reader_end_last)).assertIsDisplayed()
        button(R.string.reader_end_next).assertDoesNotExist()
        rule.onNodeWithText("The north gate").assertDoesNotExist()
        button(R.string.reader_end_back).performClick()
        assertEquals(1, books.size)
    }

    private val bar get() = rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_next_chapter))

    private fun toggle() {
        val labels =
            listOf(
                R.string.reader_reading_show_controls,
                R.string.reader_reading_hide_controls,
            ).map(::stringRes)
        rule
            .onNode(SemanticsMatcher("toggle") { it.config.getOrNull(SemanticsActions.OnClick)?.label in labels })
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()
    }

    private fun text(
        blocks: Int,
        start: ReaderPlace = ReaderPlace(0u, 0u.toUShort()),
    ) = TextReaderHarness(rule, ReaderState.Loaded(textChapter(paragraphs(blocks), start)))
        .also { it.height = 700.dp }

    @Test
    fun the_bars_come_back_once_at_the_end_of_a_text_and_stay_hidden_when_hidden_again() {
        val harness = text(20)
        harness.show()
        bar.assertDoesNotExist()

        repeat(12) { harness.scroll(0.8f) }

        bar.assertIsDisplayed()
        toggle()
        bar.assertDoesNotExist()
        rule.onNodeWithTag(TEXT_TAG).performScrollToIndex(0)
        repeat(12) { harness.scroll(0.8f) }
        bar.assertDoesNotExist()
    }

    @Test
    fun a_text_that_opens_with_its_end_on_the_screen_keeps_the_bars_hidden() {
        val harness = text(2)
        harness.show()

        rule.onNodeWithTag(END_TAG).assertExists()
        bar.assertDoesNotExist()
    }

    @Test
    fun the_bars_come_back_once_at_the_end_of_the_pages() {
        val pages = ImageReaderHarness(rule, folder.root)
        pages.framed = true
        pages.chapter = pages.chapterOf(5, startPage = 0).copy(next = ReaderNeighbour.Available(NEXT))
        pages.show()
        bar.assertDoesNotExist()

        repeat(4) { pages.scroll(2_000) }

        bar.assertIsDisplayed()
        toggle()
        pages.scroll(-2_000)
        repeat(4) { pages.scroll(2_000) }
        bar.assertDoesNotExist()
    }
}
