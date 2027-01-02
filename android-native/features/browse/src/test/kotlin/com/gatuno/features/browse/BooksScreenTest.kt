package com.gatuno.features.browse

import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.swipeDown
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseFocus
import com.gatuno.core.ffi.BrowseFocusRequest
import com.gatuno.core.ffi.BrowseLabel
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseOfflineNotice
import com.gatuno.core.ffi.BrowseQuery
import com.gatuno.core.ffi.BrowseState
import com.gatuno.core.ffi.BrowseYearOperator
import com.gatuno.core.ffi.CardReading
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.BrowseRoute
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val PHONE = "w390dp-h844dp"

internal val isPolite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

/** The books list over the fake core: what each state draws, and where each action goes. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = PHONE)
class BooksScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private fun list() = rule.onNode(hasScrollToNodeAction())

    private fun card(number: Int) = hasContentDescription("Book $number, " + text(DesignR.string.book_type_manga))

    private fun shown(state: BrowseState) = BrowseFixture(state).also { it.show(rule) }

    private fun scrollTo(matcher: SemanticsMatcher) = list().performScrollToNode(matcher).let { rule.onNode(matcher) }

    private fun search() = rule.onNode(hasSetTextAction())

    // The top bar and the search (BOOK-C3, BOOK-A2)

    @Test
    fun `a card of every layout says how far the reader is, and changes with the state`() {
        val at = CardReading.Chapter(number = 2.0, total = 3u)
        val fixture = shown(listed(2).copy(books = listOf(book(1).copy(reading = at), book(2))))
        val type = text(DesignR.string.book_type_manga)

        BrowseLayoutMode.entries.forEachIndexed { turn, mode ->
            val chapter = turn + 1
            fixture.state =
                fixture.state.copy(
                    layout = layout(mode),
                    books = listOf(book(1).copy(reading = at.copy(number = chapter.toDouble())), book(2)),
                )
            rule.waitForIdle()

            rule.onNode(hasContentDescription("Book 1, $type, Chapter $chapter of 3")).assertExists()
            rule.onNode(card(2)).assertExists()
        }
    }

    @Test
    fun `the top bar has the title and the profile action, which opens the settings`() {
        val fixture = shown(listed(3))

        rule.onNode(isHeading() and hasText(text(R.string.browse_books_title))).assertIsDisplayed()
        rule.onNode(button(text(DesignR.string.common_profile_named, "Ana"))).performClick()

        assertEquals(listOf<Destination>(Destination.SettingsHub), fixture.navigator.opened)
    }

    @Test
    fun `the search sends what is typed and its clear button empties it`() {
        val fixture = shown(listed(3))
        val clear = button(text(R.string.browse_books_search_clear))
        search().assertHeightIsAtLeast(48.dp).assert(hasContentDescription(text(R.string.browse_books_search_hint)))
        rule.onNode(clear).assertDoesNotExist()

        search().performTextInput("aki")
        assertEquals("aki", fixture.lastOf("search"))
        search().performImeAction()
        rule
            .onNode(clear)
            .assertHeightIsAtLeast(48.dp)
            .assertWidthIsAtLeast(48.dp)
            .performClick()
        rule.waitForIdle()

        assertEquals("", fixture.lastOf("search"))
        search().assert(SemanticsMatcher.expectValue(SemanticsProperties.EditableText, AnnotatedString("")))
        assertEquals(listOf("search", "search"), fixture.commands)
    }

    @Test
    fun `a late state of the core does not take a typed letter back`() {
        val fixture = shown(listed(3))
        search().performTextInput("akira")

        fixture.state = fixture.state.copy(query = BrowseQuery("ak", fixture.state.query.sort))
        rule.waitForIdle()

        search().assertTextEquals("akira")
    }

    @Test
    fun `a launch intent focuses the search once`() {
        val fixture = shown(listed(3).copy(focus = BrowseFocusRequest(1u, BrowseFocus.SEARCH)))

        search().assertIsFocused()

        assertEquals(1uL, fixture.lastOf("focusTaken"))
        assertEquals(1, fixture.commands.size)
    }

    // The books, in the three layouts (BOOK-C1, BOOK-C8, BOOK-C11)

    @Test
    fun `a tap on a card, a cover and a row opens the details of its book`() {
        val fixture = shown(listed(3))
        BrowseLayoutMode.entries.forEachIndexed { index, mode ->
            fixture.state = fixture.state.copy(layout = layout(mode))
            rule.waitForIdle()
            rule.onNode(card(index + 1)).assertHasClickAction().performClick()
        }

        assertEquals((1..3).map { Destination.BookDetails(bookId(it)) }, fixture.navigator.opened)
    }

    @Test
    fun `only the list layout shows the description`() {
        val fixture = shown(listed(3).copy(layout = layout(BrowseLayoutMode.ROWS)))
        rule.onNodeWithText("About book 1", useUnmergedTree = true).assertExists()

        fixture.state = fixture.state.copy(layout = layout(BrowseLayoutMode.GRID))
        rule.waitForIdle()

        rule.onNodeWithText("About book 1", useUnmergedTree = true).assertDoesNotExist()
    }

    @Test
    fun `nothing is laid out until the layout of the device is read`() {
        val fixture = shown(listed(3).copy(layout = null))
        rule.onNode(card(1)).assertDoesNotExist()
        rule.onNode(button(text(R.string.browse_books_filter_title))).assertExists()

        fixture.state = listed(3)
        rule.waitForIdle()

        rule.onNode(card(1)).assertExists()
    }

    // Paging (BOOK-C1, BOOK-C2)

    @Test
    fun `a first page shorter than the screen asks for the next one by itself in every layout`() {
        BrowseLayoutMode.entries.forEach { mode ->
            val fixture = BrowseFixture(listed(2, Available).copy(layout = layout(mode)))
            assertEquals(mode.name, listOf("loadMore"), pagesOf(fixture))
        }
    }

    private var current by mutableStateOf<BrowseFixture?>(null)
    private var composed = false

    /** The commands of a list that was only shown. */
    private fun pagesOf(fixture: BrowseFixture): List<String> {
        current = fixture
        if (!composed) {
            rule.setContent {
                current?.let {
                    key(it) { it.Host(BrowseRoute()) }
                }
            }
        }
        composed = true
        rule.waitForIdle()
        return fixture.commands
    }

    @Test
    fun `a long list asks for the next page only near its end, once per page, in every layout`() {
        BrowseLayoutMode.entries.forEach { mode ->
            val fixture = BrowseFixture(listed(60, Available).copy(layout = layout(mode)))
            assertEquals(mode.name, emptyList<String>(), pagesOf(fixture))

            list().performScrollToNode(card(60))
            rule.waitForIdle()
            assertEquals(mode.name, listOf("loadMore"), fixture.commands)

            fixture.state = fixture.state.copy(load = BrowseLoad.LoadingMore)
            rule.waitForIdle()
            fixture.state = listed(120, Available).copy(layout = layout(mode))
            rule.waitForIdle()
            assertEquals(mode.name, listOf("loadMore"), fixture.commands)
        }
    }

    @Test
    fun `paging goes on after the link is back with no scroll`() {
        val paused = listed(2, Available).noticed(BrowseOfflineNotice.PAGING_PAUSED)
        val fixture = shown(paused)
        assertEquals(emptyList<String>(), fixture.commands)

        fixture.state = listed(2, Available)
        rule.waitForIdle()

        assertEquals(listOf("loadMore"), fixture.commands)
    }

    @Test
    fun `a failed page and hidden pages are not asked for by the end of the list`() {
        val fixture = shown(listed(2, BrowseLoad.AppendFailed(Refused)))
        rule.onNode(isPolite and hasText(text(R.string.browse_books_load_more_error))).assertExists()
        assertEquals(emptyList<String>(), fixture.commands)
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        rule.waitForIdle()
        assertEquals(listOf("retry"), fixture.commands)

        fixture.state = listed(2, OnRequest)
        rule.waitForIdle()
        assertEquals(listOf("retry"), fixture.commands)
        rule.onNode(button(text(R.string.browse_books_load_more))).performClick()
        rule.waitForIdle()

        assertEquals(listOf("retry", "loadMore"), fixture.commands)
    }

    @Test
    fun `pull to refresh reloads and keeps the books`() {
        val fixture = shown(listed(3))

        list().performTouchInput { swipeDown(startY = height * 0.3f, endY = height * 0.95f) }
        rule.waitForIdle()

        assertEquals(listOf("refresh"), fixture.commands)
        rule.onNode(card(1)).assertExists()
    }

    @Test
    fun `a failed refresh keeps the books, says so once and offers a retry`() {
        val fixture = shown(listed(3))
        fixture.state = listed(3, BrowseLoad.Failed(Refused))
        rule.waitForIdle()

        rule.onNode(card(1)).assertExists()
        val message = hasText(text(R.string.browse_books_load_failed))
        rule.onNode(message).assertIsDisplayed()
        list().performScrollToNode(message)
        rule.onAllNodes(message).assertCountEquals(2)
        rule.onAllNodes(button(text(DesignR.string.error_retry))).onFirst().performClick()
        rule.waitForIdle()

        assertEquals("retry", fixture.commands.last())
    }

    @Test
    fun `a throttled refresh or first load says why (#973)`() {
        val throttled = BrowseLoad.Failed(BrowseFailure.Failed(ErrorCode.TooManyRequests()))
        val fixture = shown(listed(3))
        fixture.state = listed(3, throttled)
        rule.waitForIdle()

        val why = hasText(text(DesignR.string.error_code_too_many_requests))
        rule.onNode(card(1)).assertExists()
        rule.onNode(why).assertIsDisplayed()
        list().performScrollToNode(why)
        rule.onAllNodes(why).assertCountEquals(2)

        fixture.state = listed(0, throttled)
        rule.waitForIdle()

        rule.onNode(isPolite and why).assertIsDisplayed()
        rule.onNode(button(text(DesignR.string.error_retry))).assertExists()
    }

    // The views with no book

    @Test
    fun `the first load says loading once`() {
        shown(listed(0, BrowseLoad.Loading))

        rule.onAllNodes(hasContentDescription(text(DesignR.string.common_loading))).assertCountEquals(1)
        rule.onNode(button(text(R.string.browse_books_filter_title))).assertExists()
    }

    @Test
    fun `a failed first load shows a message and a Retry (BOOK-G2)`() {
        val fixture = shown(listed(0, BrowseLoad.Failed(Refused)))

        rule.onNode(isPolite and hasText(text(R.string.browse_books_load_failed))).assertIsDisplayed()
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        rule.waitForIdle()

        assertEquals(listOf("retry"), fixture.commands)
    }

    @Test
    fun `an empty server and no match are announced`() {
        val fixture = shown(listed(0))
        rule.onNode(isPolite and hasText(text(R.string.browse_books_no_books_found))).assertIsDisplayed()

        fixture.state = listed(0).filtered(BrowseActiveFilter.Type(BrowseBookType.MANGA))
        rule.waitForIdle()

        rule.onNode(isPolite and hasText(text(R.string.browse_books_no_books_found))).assertIsDisplayed()
    }

    @Test
    fun `hidden pages with no book offer to load more and not an empty server`() {
        val fixture = shown(listed(0, OnRequest).copy(total = 90u))

        rule.onNodeWithText(text(R.string.browse_books_no_books_found)).assertDoesNotExist()
        rule.onNode(button(text(R.string.browse_books_load_more))).performClick()
        rule.waitForIdle()

        assertEquals(listOf("loadMore"), fixture.commands)
    }

    // Offline (BOOK-O1, BOOK-O3, BOOK-O4, BOOK-O6, BOOK-A3)

    @Test
    fun `saved books are listed under a note, which says what the filters can hide`() {
        val fixture = shown(listed(3).noticed(BrowseOfflineNotice.SAVED_BOOKS))
        val saved = text(R.string.browse_books_offline_notice)
        rule.onNode(isPolite and hasText(saved)).assertIsDisplayed()

        fixture.state = fixture.state.filtered(BrowseActiveFilter.Type(BrowseBookType.MANGA))
        rule.waitForIdle()

        val limits = text(R.string.browse_books_offline_filters_notice)
        rule.onNode(isPolite and hasText("$saved $limits")).assertIsDisplayed()
    }

    @Test
    fun `the end of the saved books is a note under both`() {
        shown(listed(3).noticed(BrowseOfflineNotice.END_OF_SAVED_BOOKS))

        rule.onNode(isPolite and hasText(text(R.string.browse_books_offline_notice))).assertExists()
        scrollTo(isPolite and hasText(text(R.string.browse_books_offline_end_of_list))).assertIsDisplayed()
    }

    @Test
    fun `paused paging has a note with the refresh as a button and as an action`() {
        val fixture = shown(listed(3, Available).noticed(BrowseOfflineNotice.PAGING_PAUSED))
        val note = scrollTo(isPolite and hasText(text(R.string.browse_books_offline_paging_paused)))

        val actions =
            note
                .fetchSemanticsNode()
                .config
                .getOrNull(SemanticsActions.CustomActions)
                .orEmpty()
        assertEquals(listOf(text(R.string.browse_books_offline_refresh_action)), actions.map { it.label })
        rule.runOnIdle { actions.single().action() }
        rule.onNode(button(text(R.string.browse_books_refresh))).performClick()
        rule.waitForIdle()
        assertEquals(listOf("refresh", "refresh"), fixture.commands)

        fixture.state = fixture.state.copy(load = BrowseLoad.Refreshing)
        rule.waitForIdle()
        rule.onNode(button(text(R.string.browse_books_refresh))).assertIsNotEnabled()
    }

    @Test
    fun `offline with no match refreshes and with nothing saved retries`() {
        val fixture = shown(listed(0).noticed(BrowseOfflineNotice.NO_MATCH))
        rule.onNode(isPolite and hasText(text(R.string.browse_books_offline_no_match))).assertIsDisplayed()
        rule.onNode(button(text(R.string.browse_books_refresh))).performClick()

        val nothing = listed(0, BrowseLoad.Failed(BrowseFailure.Offline))
        fixture.state = nothing.noticed(BrowseOfflineNotice.NOTHING_SAVED)
        rule.waitForIdle()
        rule.onNode(isPolite and hasText(text(DesignR.string.offline_empty_title))).assertIsDisplayed()
        rule.onNode(button(text(DesignR.string.error_retry))).performClick()
        fixture.state = fixture.state.copy(load = BrowseLoad.Loading)
        rule.waitForIdle()

        rule.onNode(button(text(DesignR.string.error_retry))).assertIsNotEnabled()
        assertEquals(listOf("refresh", "retry"), fixture.commands)
    }

    // The chips and what is announced (BOOK-C6)

    @Test
    fun `each applied value is a chip that takes it out, by its name or a word for it`() {
        val year = BrowseActiveFilter.Year(2020u, BrowseYearOperator.AFTER)
        val tag = BrowseActiveFilter.ExcludedTag(BrowseLabel("t1", "Romance"))
        val unknown = BrowseActiveFilter.IncludedTag(BrowseLabel("t2", null))
        val fixture = shown(listed(3).filtered(year, tag, unknown))
        rule.onNode(button(text(R.string.browse_books_filter_action, 3))).assertExists()

        val names =
            listOf(
                text(R.string.browse_books_operator_after) + " 2020",
                text(R.string.browse_books_filter_excluded, "Romance"),
                text(R.string.browse_books_filter_unknown_tag),
            )
        names.forEach {
            rule
                .onNode(
                    button(text(R.string.browse_books_filter_remove, it)),
                ).assertHeightIsAtLeast(48.dp)
                .performClick()
        }
        rule.waitForIdle()

        val removed =
            fixture.screen.script.commands
                .map { it.arguments.single() }
        assertEquals(listOf(year, tag, unknown), removed)
    }

    @Test
    fun `the count is announced for each new answer and not while one loads`() {
        val fixture = shown(listed(3))

        fun count(books: Int) = isPolite and hasContentDescription("$books", substring = true)
        rule.onNode(count(3)).assertExists()

        fixture.state = listed(0, BrowseLoad.Loading)
        rule.waitForIdle()
        rule.onNode(count(3)).assertDoesNotExist()
        fixture.state = listed(1)
        rule.waitForIdle()

        rule.onNode(count(1)).assertExists()
    }

    @Test
    fun `typing another word replaces the text`() {
        val fixture = shown(listed(3))
        search().performTextInput("a")
        search().performTextReplacement("b")
        assertEquals("b", fixture.lastOf("search"))
    }

    @Test
    @Config(qualifiers = PHONE, fontScale = 2f)
    fun `at twice the font size the controls keep their targets and the views are reachable`() {
        val fixture = shown(listed(3).noticed(BrowseOfflineNotice.SAVED_BOOKS))
        rule.onNode(button(text(R.string.browse_books_filter_title))).assertIsDisplayed().assertWidthIsAtLeast(48.dp)
        search().assertHeightIsAtLeast(48.dp).assertIsDisplayed()

        fixture.state = listed(0).noticed(BrowseOfflineNotice.NO_MATCH)
        rule.waitForIdle()

        rule.onNode(button(text(R.string.browse_books_refresh))).assertExists()
    }
}
