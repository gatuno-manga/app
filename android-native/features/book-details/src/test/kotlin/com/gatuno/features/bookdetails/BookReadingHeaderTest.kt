package com.gatuno.features.bookdetails

import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.width
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsReadCount
import com.gatuno.core.ffi.Destination
import com.gatuno.features.bookdetails.components.molecules.ReadCountTags
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The number in the button and "N of M read" (`BOOK-C22`, `BOOK-C23`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BookReadingHeaderTest {
    @get:Rule
    val rule = createComposeRule()

    private val resume = BookDetailsPrimary.Continue(chapterId(2), 11u)

    private fun content(
        primary: BookDetailsPrimary = resume,
        number: Double? = null,
        read: BookDetailsReadCount? = null,
    ) = loaded(details(primary = primary).copy(primaryNumber = number, read = read))

    private fun show(
        primary: BookDetailsPrimary = resume,
        number: Double? = null,
        read: BookDetailsReadCount? = null,
    ) = BookDetailsFixture(content(primary, number, read)).also { it.show(rule) }

    private fun words(value: String) = rule.onNodeWithText(value, useUnmergedTree = true)

    private fun said(value: String) = rule.onNodeWithContentDescription(value)

    private fun filledShare(): Float {
        fun width(tag: String) = rule.onNodeWithTag(tag, useUnmergedTree = true).getUnclippedBoundsInRoot().width
        return width(ReadCountTags.FILLED) / width(ReadCountTags.BAR)
    }

    @Test
    fun `the button names the chapter and is read as a sentence`() {
        val fixture = show(number = 118.0)

        words("Continue · Chapter 118").assertExists()
        said("Continue, chapter 118").assertHasClickAction().performClick()
        assertEquals(listOf<Destination>(Destination.Reader(chapterId(2), null)), fixture.navigator.opened)
    }

    @Test
    fun `a book not started names its first chapter`() {
        show(primary = BookDetailsPrimary.Start(chapterId(1)), number = 1.0)

        words("Start · Chapter 1").assertExists()
        said("Start, chapter 1").assertHasClickAction()
    }

    @Test
    fun `with no number it only continues, and a book not started only starts`() {
        val fixture = show(number = null)
        words("Continue reading").assertExists()

        fixture.state = content(primary = BookDetailsPrimary.Start(chapterId(1)))
        words("Start reading").assertExists()
        words("Continue reading").assertDoesNotExist()
    }

    @Test
    fun `the count is drawn, filled as far as it goes, and read as a sentence`() {
        val fixture = show(read = BookDetailsReadCount(read = 30u, total = 120u))

        words("30 of 120 read").assertExists()
        said("30 of 120 chapters read").assertExists()
        assertEquals(0.25f, filledShare(), 0.01f)

        fixture.state = content(read = BookDetailsReadCount(read = 0u, total = 1u))
        words("0 of 1 read").assertExists()
        said("0 of 1 chapter read").assertExists()
        assertEquals(0f, filledShare(), 0.01f)
    }

    @Test
    fun `a finished book has the count and no button`() {
        show(primary = BookDetailsPrimary.Finished, read = BookDetailsReadCount(read = 120u, total = 120u))

        words("120 of 120 read").assertExists()
        words("Continue reading").assertDoesNotExist()
        words("Start reading").assertDoesNotExist()
        assertEquals(1f, filledShare(), 0.01f)
    }

    @Test
    fun `with the number of chapters not known there is no count`() {
        show(read = null)

        rule.onNodeWithTag(ReadCountTags.BAR, useUnmergedTree = true).assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp")
    fun `in Portuguese the number has a comma and the texts their plurals`() {
        val fixture = show(number = 10.5, read = BookDetailsReadCount(read = 117u, total = 120u))

        words("Continuar · Capítulo 10,5").assertExists()
        said("Continuar, capítulo 10,5").assertExists()
        words("117 de 120 lidos").assertExists()
        said("117 de 120 capítulos lidos").assertExists()

        fixture.state = content(read = BookDetailsReadCount(read = 0u, total = 1u))
        words("0 de 1 lido").assertExists()
        said("0 de 1 capítulo lido").assertExists()

        fixture.state = content(primary = BookDetailsPrimary.Start(chapterId(1)), number = 1.0)
        words("Começar · Capítulo 1").assertExists()
        said("Começar, capítulo 1").assertExists()
    }
}
