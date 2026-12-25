package com.gatuno.features.browse

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseQuery
import com.gatuno.featureapi.TabReselected
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The place in the list and the typed search: what keeps them and what sends the list to its top. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BooksPlaceTest {
    @get:Rule
    val rule = createComposeRule()

    private fun list() = rule.onNode(hasScrollToNodeAction())

    private fun card(number: Int) =
        rule.onNode(hasContentDescription("Book $number, " + text(DesignR.string.book_type_manga)))

    private fun search() = rule.onNode(hasSetTextAction())

    /** Shows [fixture] and puts book 41 at the top of the screen. */
    private fun scrolled(fixture: BrowseFixture): StateRestorationTester {
        val tester = StateRestorationTester(rule)
        fixture.show(rule, setContent = { content -> tester.setContent { content() } })
        list().performScrollToIndex(41)
        rule.waitForIdle()
        card(41).assertIsDisplayed()
        return tester
    }

    @Test
    fun `a recreation keeps the place and the typed text`() {
        val fixture = BrowseFixture(listed(60))
        val tester = scrolled(fixture)
        search().performTextInput("akira")

        tester.emulateSavedInstanceStateRestore()

        card(41).assertIsDisplayed()
        search().assertTextEquals("akira")
    }

    @Test
    fun `a change of the layout keeps the place`() {
        val fixture = BrowseFixture(listed(60))
        scrolled(fixture)

        fixture.state = fixture.state.copy(layout = layout(BrowseLayoutMode.ROWS))
        rule.waitForIdle()

        card(41).assertIsDisplayed()
    }

    /** What process death leaves: the saved state, and a new list object with nothing loaded. */
    private fun dead(fixture: BrowseFixture): StateRestorationTester {
        val tester = scrolled(fixture)
        fixture.browse.first = listed(0, BrowseLoad.Loading)
        fixture.owner = Owner()
        tester.emulateSavedInstanceStateRestore()
        assertEquals(2, fixture.browse.screens.size)
        return tester
    }

    @Test
    fun `after process death the list pages back to the place, and stops there`() {
        val fixture = BrowseFixture(listed(60))
        dead(fixture)

        listOf(20, 40).forEachIndexed { page, books ->
            fixture.state = listed(books, Available)
            rule.waitForIdle()
            assertEquals(List(page + 1) { "loadMore" }, fixture.commands.distinctRuns(page + 1))
            fixture.state = listed(books, BrowseLoad.LoadingMore)
            rule.waitForIdle()
        }
        fixture.state = listed(60, Available)
        rule.waitForIdle()

        card(41).assertIsDisplayed()
        val asked = fixture.commands.size
        fixture.state = listed(80, Available)
        rule.waitForIdle()
        card(41).assertIsDisplayed()
        assertEquals(asked, fixture.commands.size)
    }

    /** The paging back and the end of the list can both ask for a page; the core takes the first. */
    private fun List<String>.distinctRuns(pages: Int): List<String> {
        assertTrue("$this", size in pages..pages * 2)
        return take(pages)
    }

    @Test
    fun `after process death a shorter list ends the way back at its end`() {
        val fixture = BrowseFixture(listed(60))
        dead(fixture)

        fixture.state = listed(5)
        rule.waitForIdle()
        fixture.state = listed(60)
        rule.waitForIdle()

        card(41).assertDoesNotExist()
    }

    @Test
    fun `another query starts at the top and another answer to the same one does not`() {
        val fixture = BrowseFixture(listed(60))
        scrolled(fixture)
        fixture.state = listed(80, BrowseLoad.Refreshing)
        rule.waitForIdle()
        card(41).assertIsDisplayed()

        fixture.state = listed(60).copy(query = BrowseQuery("", BrowseListSort.TITLE_ASCENDING))
        rule.waitForIdle()

        card(1).assertIsDisplayed()
    }

    @Test
    fun `a tap on the current tab goes to the top, and the tap before the list opened does not`() {
        val fixture = BrowseFixture(listed(60))
        fixture.reselected = TabReselected(2)
        scrolled(fixture)

        fixture.reselected = TabReselected(3)
        rule.waitForIdle()

        card(1).assertIsDisplayed()
        card(41).assertDoesNotExist()
        assertEquals(emptyList<String>(), fixture.commands)
    }

    @Test
    fun `after process death a filtered list, whose filters are gone, starts at the top`() {
        val filtered = listed(60).filtered(BrowseActiveFilter.Type(BrowseBookType.MANGA))
        val fixture = BrowseFixture(filtered)
        dead(fixture)

        fixture.state = listed(60)
        rule.waitForIdle()

        card(1).assertIsDisplayed()
        card(41).assertDoesNotExist()
    }

    /** Pages of the way back until [move], which ends it: the books of the place come and it stays away. */
    private fun givenUp(
        fixture: BrowseFixture,
        move: () -> Unit,
    ) {
        dead(fixture)
        fixture.state = listed(20, Available)
        rule.waitForIdle()
        move()
        rule.waitForIdle()
        fixture.state = listed(60)
        rule.waitForIdle()
        card(41).assertDoesNotExist()
    }

    @Test
    fun `a scroll of a screen reader ends the way back`() {
        givenUp(BrowseFixture(listed(60))) {
            list().performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, -300f) }
        }
    }

    @Test
    fun `a tap on the current tab ends the way back`() {
        val fixture = BrowseFixture(listed(60))
        givenUp(fixture) { fixture.reselected = TabReselected(1) }

        card(1).assertIsDisplayed()
    }
}
