package com.gatuno.features.bookdetails

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsRemoval
import com.gatuno.core.ffi.BookDetailsSelection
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

/** The details of a book on a tablet, and with large text. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class BookDetailsLayoutTest {
    @get:Rule
    val rule = createComposeRule()

    private val long =
        loaded(details((1..60).map { chapter(it) }, primary = BookDetailsPrimary.Start(chapterId(1))))

    private fun list() = rule.onNode(hasScrollToNodeAction())

    private fun title() = rule.onNode(hasText("Red Blade") and isHeading())

    private val tab get() = text(R.string.book_details_books_chapter_count)

    @Test
    @Config(qualifiers = "w1194dp-h834dp")
    fun `from 840 dp the chapters are beside the info and scroll on their own`() {
        BookDetailsFixture(long).show(rule)
        val info = title().getUnclippedBoundsInRoot()
        val chapters = rule.onNodeWithText(tab).getUnclippedBoundsInRoot()
        assertTrue("$chapters is beside $info", chapters.left >= info.right)
        assertEquals(384f, (info.right - info.left).value, 1f)
        rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollBy)).assertCountEquals(2)

        list().performScrollToNode(hasText("Chapter 50 - Part 50"))

        title().assertIsDisplayed()
        assertEquals(info, title().getUnclippedBoundsInRoot())
        rule.onAllNodesWithText("Red Blade").assertCountEquals(1)
    }

    @Test
    @Config(qualifiers = "w834dp-h1194dp")
    fun `in a medium window the texts are beside the cover and the chapters under them`() {
        BookDetailsFixture(long).show(rule)
        val info = title().getUnclippedBoundsInRoot()

        assertTrue("${info.left}", info.left >= (24 + 160 + 24).dp - 1.dp)
        assertTrue(rule.onNodeWithText(tab).getUnclippedBoundsInRoot().top > info.bottom)
        val button = rule.onNodeWithText(text(R.string.book_details_books_start_reading)).getUnclippedBoundsInRoot()
        assertEquals(320f, (button.right - button.left).value, 1f)
    }

    @Test
    @Config(qualifiers = "w320dp-h640dp")
    fun `at font scale 2 the texts of the page are whole`() {
        RuntimeEnvironment.setFontScale(2f)
        BookDetailsFixture(long).show(rule)

        listOf("Red Blade", "Kenji Sato, Aya Mori").forEach { rule.assertWhole(it) }
        list().performScrollToNode(hasText("Chapter 2 - Part 2"))
        rule.assertWhole("Chapter 2 - Part 2")
    }

    @Test
    @Config(qualifiers = "pt-w320dp-h640dp")
    fun `at font scale 2 the actions of a selection keep their words whole in Portuguese`() {
        RuntimeEnvironment.setFontScale(2f)
        val every = BookDetailsSelection(4u, 1u, 1u, 1u, 1u, BookDetailsRemoval(1u, 10uL))
        val picked = details(listOf(chapter(1))).copy(downloads = NoDownloads.copy(selection = every))
        BookDetailsFixture(loaded(picked)).show(rule)

        // Not `assertWhole`: a centred label is laid out at the full width, so its line ends past its box.
        listOf(
            R.string.book_details_books_selection_download,
            R.string.book_details_books_selection_pause,
            R.string.book_details_books_selection_resume,
            R.string.book_details_books_selection_retry,
            R.string.book_details_books_selection_delete,
        ).forEach {
            val label = text(it)
            val layout = rule.layoutOf(label)
            repeat(layout.lineCount) { line ->
                val wide = layout.getLineRight(line) - layout.getLineLeft(line)
                assertTrue("$label is cut: $wide in ${layout.size}", wide <= layout.size.width + 1)
                val end = layout.getLineEnd(line)
                assertTrue("$label has a broken word at $end", end == label.length || label[end - 1].isWhitespace())
            }
            rule.onNodeWithText(label).assertIsDisplayed()
            val box = rule.onNodeWithText(label).getUnclippedBoundsInRoot()
            assertTrue("$label is off the screen: $box", box.left >= 0.dp && box.right <= 320.dp)
        }
    }
}
