package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.gatuno.core.ffi.CardReading
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val TITLE = "Blue Period"
private const val TAG = "card"
private val Halfway = CardReading.Chapter(number = 60.0, total = 120u)
private val NoTotal = CardReading.Chapter(number = 10.5, total = null)

private typealias Layout = @Composable (book: BookSummary) -> Unit

private val Grid: Layout = { BookGridCard(it, {}, Modifier.testTag(TAG).width(180.dp)) }
private val CoverOnly: Layout = { BookCoverCard(it, {}, Modifier.testTag(TAG).width(180.dp)) }
private val Row: Layout = { BookListRow(it, {}, Modifier.testTag(TAG)) }

/** What the three layouts of a card say of the reading (`BOOK-C24`, `HOME-C21`). */
@RunWith(RobolectricTestRunner::class)
class BookReadingTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(
        layout: Layout,
        reading: CardReading?,
        fontScale: Float = 1f,
    ) = rule.setContent {
        GatunoTheme(ThemeChoice.Light, false) {
            val density = LocalDensity.current
            CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale)) {
                layout(BookSummary(TITLE, null, null, reading = reading))
            }
        }
    }

    private fun assertText(text: String) {
        rule.onNodeWithText(text, useUnmergedTree = true).assertExists()
    }

    private fun bar() = rule.onNodeWithTag(BookReadingTestTags.BAR, useUnmergedTree = true)

    private fun filledShare(): Float {
        val filled = rule.onNodeWithTag(BookReadingTestTags.FILLED, useUnmergedTree = true)
        return filled.getUnclippedBoundsInRoot().width / bar().getUnclippedBoundsInRoot().width
    }

    private fun assertWithTotal(layout: Layout) {
        show(layout, Halfway)
        assertText("Ch. 60 of 120")
        rule.onNodeWithContentDescription("$TITLE, Chapter 60 of 120").assertExists()
        assertEquals(0.5f, filledShare(), 0.02f)
    }

    private fun assertWithNoTotal(layout: Layout) {
        show(layout, NoTotal)
        assertText("Ch. 10.5")
        rule.onNodeWithContentDescription("$TITLE, Chapter 10.5").assertExists()
        bar().assertDoesNotExist()
    }

    private fun assertFinished(layout: Layout) {
        show(layout, CardReading.Finished)
        assertText("Completed")
        rule.onNodeWithContentDescription("$TITLE, Completed").assertExists()
        assertEquals(1f, filledShare(), 0.02f)
    }

    private fun assertUntouched(layout: Layout) {
        show(layout, null)
        rule.onNodeWithContentDescription(TITLE).assertExists()
        rule.onNodeWithText("Ch.", substring = true, useUnmergedTree = true).assertDoesNotExist()
        bar().assertDoesNotExist()
    }

    @Test
    fun the_grid_card_says_the_chapter_of_the_total() = assertWithTotal(Grid)

    @Test
    fun the_cover_card_says_the_chapter_of_the_total() = assertWithTotal(CoverOnly)

    @Test
    fun the_list_row_says_the_chapter_of_the_total() = assertWithTotal(Row)

    @Test
    fun the_grid_card_with_no_total_says_the_chapter_alone() = assertWithNoTotal(Grid)

    @Test
    fun the_cover_card_with_no_total_says_the_chapter_alone() = assertWithNoTotal(CoverOnly)

    @Test
    fun the_list_row_with_no_total_says_the_chapter_alone() = assertWithNoTotal(Row)

    @Test
    fun the_grid_card_of_a_read_book_says_so() = assertFinished(Grid)

    @Test
    fun the_cover_card_of_a_read_book_says_so() = assertFinished(CoverOnly)

    @Test
    fun the_list_row_of_a_read_book_says_so() = assertFinished(Row)

    @Test
    fun the_grid_card_with_no_progress_is_as_before() = assertUntouched(Grid)

    @Test
    fun the_cover_card_with_no_progress_is_as_before() = assertUntouched(CoverOnly)

    @Test
    fun the_list_row_with_no_progress_is_as_before() = assertUntouched(Row)

    @Test
    @Config(qualifiers = "pt")
    fun the_words_are_portuguese_on_a_portuguese_device() {
        show(Grid, Halfway)
        assertText("Cap. 60 de 120")
        rule.onNodeWithContentDescription("$TITLE, Capítulo 60 de 120").assertExists()
    }

    @Test
    @Config(qualifiers = "pt")
    fun a_read_book_is_concluded_in_portuguese() {
        show(Row, CardReading.Finished)
        assertText("Concluído")
    }

    /** On the cover the texts lie above the bar, so neither hides the other. */
    @Test
    fun the_line_of_a_cover_card_ends_above_the_bar_at_font_scale_200() {
        show(CoverOnly, Halfway, fontScale = 2f)
        val line = rule.onNodeWithText("Ch. 60 of 120", useUnmergedTree = true).getUnclippedBoundsInRoot()
        assertTrue(line.bottom <= bar().getUnclippedBoundsInRoot().top)
        assertTrue(line.height.value > 0f)
    }

    @Test
    @Config(qualifiers = "pt")
    fun `a number between two others has the comma of Portuguese, drawn and said`() {
        show(Grid, NoTotal)

        assertText("Cap. 10,5")
        rule.onNodeWithContentDescription("$TITLE, Capítulo 10,5").assertExists()
    }
}
