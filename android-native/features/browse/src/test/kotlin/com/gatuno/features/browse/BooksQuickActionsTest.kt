package com.gatuno.features.browse

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.Destination
import com.gatuno.testing.fakes.ANA
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The quick actions of a book of the books list (`BOOK-G7`), in its three layouts. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BooksQuickActionsTest {
    @get:Rule
    val rule = createComposeRule()

    private val sheet =
        SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, text(DesignR.string.book_actions))

    private fun press(number: Int) {
        val name = "Book $number, " + text(DesignR.string.book_type_manga)
        rule.onNode(hasContentDescription(name)).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(sheet).assertExists()
    }

    private fun choose(action: Int) {
        rule.onNode(hasClickAction() and hasText(text(action))).performClick()
        rule.waitForIdle()
        rule.onNode(sheet).assertDoesNotExist()
    }

    private fun pressedIn(mode: BrowseLayoutMode) =
        BrowseFixture(listed(3).copy(layout = layout(mode))).also {
            it.show(rule)
            press(2)
        }

    private fun assertDownloads(mode: BrowseLayoutMode) {
        val fixture = pressedIn(mode)
        choose(DesignR.string.book_actions_download)
        assertEquals(listOf(BookToDownload(bookId(2), ANA.userId, 3u)), fixture.bookActions.asked)
        assertEquals(0, fixture.navigator.opened.size)
    }

    @Test
    fun `a long press on a grid card opens the sheet and downloads its book`() = assertDownloads(BrowseLayoutMode.GRID)

    @Test
    fun `a long press on a cover opens the sheet and downloads its book`() =
        assertDownloads(BrowseLayoutMode.COVER_ONLY)

    @Test
    fun `a long press on a row opens the sheet and downloads its book`() = assertDownloads(BrowseLayoutMode.ROWS)

    @Test
    fun `open goes where a tap goes`() {
        val fixture = pressedIn(BrowseLayoutMode.GRID)
        choose(DesignR.string.book_actions_open)
        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(2))), fixture.navigator.opened)
    }

    @Test
    fun `the sheet is there after a rotation and closes on a sign-out`() {
        val fixture = BrowseFixture()
        val tester = StateRestorationTester(rule)
        fixture.show(rule, setContent = { tester.setContent(it) })
        press(1)

        tester.emulateSavedInstanceStateRestore()
        rule.waitForIdle()
        rule.onNode(sheet).assertExists()

        fixture.bookActions.user = AuthState.SignedOut
        rule.waitForIdle()
        rule.onNode(sheet).assertDoesNotExist()
    }
}
