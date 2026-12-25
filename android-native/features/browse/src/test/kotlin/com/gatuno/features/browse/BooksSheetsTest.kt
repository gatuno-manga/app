package com.gatuno.features.browse

import android.content.Context
import android.view.accessibility.AccessibilityManager
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasStateDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseFilterDraft
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseFilterOptions
import com.gatuno.core.ffi.BrowseFilterSheet
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseLogic
import com.gatuno.core.ffi.BrowsePick
import com.gatuno.core.ffi.BrowseSensitiveClass
import com.gatuno.core.ffi.BrowseTagPick
import com.gatuno.core.ffi.BrowseYearOperator
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val PHONE = "w390dp-h844dp"
private const val TABLET = "w1194dp-h834dp"
private const val READER_TIME = 1_000L

/** The sort, the view options and the filter sheets (`BOOK-C4` to `BOOK-C8`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = PHONE)
class BooksSheetsTest {
    @get:Rule
    val rule = createComposeRule()

    private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)

    private fun pane(title: Int) = SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, text(title))

    private fun open(control: String) = rule.onNode(button(control)).performClick().also { rule.waitForIdle() }

    /** What a swipe down does, as the handle of the sheet offers it to a screen reader. */
    private fun dismiss() =
        rule
            .onNode(SemanticsMatcher.keyIsDefined(SemanticsActions.Dismiss))
            .performSemanticsAction(SemanticsActions.Dismiss)

    private fun inFilters() = hasAnyAncestor(pane(R.string.browse_books_filter_title))

    private fun filters(sheet: BrowseFilterSheet = sheet()) =
        BrowseFixture(listed(3).copy(filterSheet = sheet)).also { it.show(rule) }

    /** The node of the filter sheet, scrolled into view. */
    private fun found(matcher: SemanticsMatcher) =
        rule.onAllNodes(hasScrollToNodeAction()).onLast().performScrollToNode(matcher).let {
            rule.onNode(
                matcher and inFilters(),
            )
        }

    private fun field(hint: Int) = found(hasSetTextAction() and hasContentDescription(text(hint)))

    @Test
    fun `the sort sheet has eight radio items, and picking one applies it and closes`() {
        val fixture = BrowseFixture().also { it.show(rule) }
        val sort = text(R.string.browse_books_sort_action, text(R.string.browse_books_sort_most_recent_added))
        open(sort)
        rule.onNode(pane(R.string.browse_books_sort_title)).assertExists()
        rule.onAllNodes(radio).assertCountEquals(8)
        rule.onNode(radio and hasText(text(R.string.browse_books_sort_most_recent_added))).assertIsSelected()

        rule.onNode(radio and hasText(text(R.string.browse_books_sort_alphabetical_a_z))).performClick()
        rule.waitForIdle()

        assertEquals(BrowseListSort.TITLE_ASCENDING, fixture.lastOf("sort"))
        rule.onNode(pane(R.string.browse_books_sort_title)).assertDoesNotExist()
    }

    @Test
    fun `the view options switch the layout and, on a phone, the columns`() {
        val fixture = BrowseFixture().also { it.show(rule) }
        open(text(R.string.browse_books_view_options))
        rule.onNode(radio and hasContentDescription(text(R.string.browse_books_view_grid))).assertIsSelected()
        rule.onNode(radio and hasText("2")).assertIsSelected().assertHeightIsAtLeast(48.dp)

        rule.onNode(radio and hasContentDescription(text(R.string.browse_books_view_cover))).performClick()
        rule.onNode(radio and hasText("4")).performClick()
        rule.waitForIdle()

        assertEquals(BrowseLayoutMode.COVER_ONLY to 4u, fixture.lastOf("setLayout") to fixture.lastOf("setColumns"))
    }

    @Test
    @Config(qualifiers = TABLET)
    fun `a wide window has no columns to choose`() {
        BrowseFixture().show(rule)
        open(text(R.string.browse_books_view_options))

        rule.onAllNodes(radio).assertCountEquals(3)
    }

    @Test
    fun `the filter action asks the core for the sheet`() {
        val fixture = BrowseFixture().also { it.show(rule) }
        open(text(R.string.browse_books_filter_title))

        assertEquals(listOf("openFilters"), fixture.commands)
        rule.onNode(pane(R.string.browse_books_filter_title)).assertDoesNotExist()
    }

    @Test
    fun `the edits of the draft go to the core as they are made`() {
        val fixture = filters()

        found(hasText(text(DesignR.string.book_type_manga))).assertIsOff().assertHeightIsAtLeast(48.dp).performClick()
        assertEquals(BrowseFilterEdit.Type(BrowseBookType.MANGA, BrowsePick.CHOSEN), fixture.lastOf("editFilter"))
        found(hasText(text(R.string.browse_books_sensitive_gore))).performClick()
        val gore = BrowseFilterEdit.Sensitive(BrowseSensitiveClass.GORE, BrowsePick.CHOSEN)
        assertEquals(gore, fixture.lastOf("editFilter"))
        found(hasText("Otomo")).performClick()
        assertEquals(BrowseFilterEdit.Author("id Otomo", BrowsePick.CHOSEN), fixture.lastOf("editFilter"))
        rule.onNode(button(text(R.string.browse_books_apply_filters))).performClick()
        rule.waitForIdle()

        assertEquals("applyFilters", fixture.commands.last())
        assertTrue("cancelFilters" !in fixture.commands)
    }

    @Test
    fun `a tag goes from off to selected, to excluded and back, and says which it is`() {
        val fixture = filters()

        fun tap(state: Int): Any? {
            found(hasText("Drama") and hasStateDescription(text(state))).performClick()
            return fixture.lastOf("editFilter")
        }

        fun draw(draft: BrowseFilterDraft) {
            fixture.state = fixture.state.copy(filterSheet = sheet(draft))
            rule.waitForIdle()
        }
        assertEquals(BrowseFilterEdit.Tag("id Drama", BrowseTagPick.INCLUDED), tap(R.string.browse_books_tag_off))
        draw(EmptyDraft.copy(includedTags = listOf("id Drama")))
        assertEquals(BrowseFilterEdit.Tag("id Drama", BrowseTagPick.EXCLUDED), tap(R.string.browse_books_tag_included))
        draw(EmptyDraft.copy(excludedTags = listOf("id Drama")))
        assertEquals(BrowseFilterEdit.Tag("id Drama", BrowseTagPick.OFF), tap(R.string.browse_books_tag_excluded))
    }

    @Test
    fun `the logic and the operator are menus`() {
        val fixture = filters()
        val after = hasStateDescription(text(R.string.browse_books_operator_after))
        found(hasContentDescription(text(R.string.browse_books_year_operator)) and after).performClick()
        rule.onNode(hasText(text(R.string.browse_books_operator_equal))).performClick()
        rule.waitForIdle()
        assertEquals(BrowseFilterEdit.YearOperator(BrowseYearOperator.EQUAL), fixture.lastOf("editFilter"))

        found(hasContentDescription(text(R.string.browse_books_excluded_logic))).performClick()
        rule.onNode(hasText(text(R.string.browse_books_excluded_all))).performClick()
        rule.waitForIdle()

        assertEquals(BrowseFilterEdit.ExcludedTagLogic(BrowseLogic.ALL), fixture.lastOf("editFilter"))
    }

    @Test
    fun `the year takes four digits and Clear empties it with the draft`() {
        val fixture = filters(sheet(EmptyDraft.copy(includedTags = listOf("id Drama"))))
        val year = { field(R.string.browse_books_publication_year) }
        year().performTextInput("20201")
        year().assertTextEquals("2020")
        assertEquals(BrowseFilterEdit.Year(2020u), fixture.lastOf("editFilter"))
        year().performTextReplacement("0")
        assertEquals(BrowseFilterEdit.Year(null), fixture.lastOf("editFilter"))
        year().performTextInput("1999")

        rule.onNode(button(text(R.string.browse_books_clear_filters))).performClick()
        rule.waitForIdle()

        year().assert(SemanticsMatcher.expectValue(SemanticsProperties.EditableText, AnnotatedString("")))
        assertEquals("clearFilters", fixture.commands.last())
        fixture.state = fixture.state.copy(filterSheet = sheet())
        rule.waitForIdle()
        rule.onNode(button(text(R.string.browse_books_clear_filters))).assertIsNotEnabled()
    }

    @Test
    fun `thousands of tags are drawn a screenful at a time and narrowed by the field`() {
        val names = (1..5000).map { "Tag number $it" } + "Ação"
        filters(sheet(tags = options(*names.toTypedArray())))
        val hint = text(R.string.browse_books_filter_tags_hint)
        rule.waitUntil { rule.onAllNodes(hasContentDescription(hint)).fetchSemanticsNodes().isNotEmpty() }
        val search = field(R.string.browse_books_filter_tags_hint)
        val drawn = rule.onAllNodes(hasText("Tag number", substring = true)).fetchSemanticsNodes().size
        assertTrue("$drawn chips", drawn in 1..200)

        search.performTextInput("acao")
        rule.waitForIdle()

        found(hasText("Ação")).assertIsDisplayed()
        rule.onAllNodes(hasText("Tag number", substring = true)).assertCountEquals(0)
        field(R.string.browse_books_filter_tags_hint).performTextReplacement("zzz")
        found(hasText(text(R.string.browse_books_filter_no_options))).assertExists()
    }

    @Test
    fun `options that are not saved say so and options that failed can be asked for again`() {
        val offline = BrowseFilterOptions.Failed(BrowseFailure.Offline)
        val fixture = filters(sheet(tags = offline, authors = BrowseFilterOptions.Failed(Refused)))
        found(hasText(text(R.string.browse_books_offline_filters_notice))).assertExists()
        found(hasText(text(R.string.browse_books_filter_offline_not_saved))).assertExists()
        found(hasText(text(R.string.browse_books_filter_load_error))).assertExists()

        found(button(text(R.string.browse_books_filter_retry))).performClick()
        rule.waitForIdle()

        assertEquals(listOf("retryFilterOptions"), fixture.commands)
    }

    @Test
    fun `no sensitive class is on offer while the setting hides them`() {
        filters(sheet().copy(sensitive = emptyList()))

        rule.onNode(hasText(text(R.string.browse_books_sensitive_content))).assertDoesNotExist()
    }

    @Test
    fun `a chosen author is checked`() {
        filters(sheet(EmptyDraft.copy(authors = listOf("id Otomo"))))

        found(hasText("Otomo")).assertIsOn()
    }

    @Test
    @Config(qualifiers = TABLET)
    fun `on a wide window the filters are a named side sheet and the list is hidden from TalkBack`() {
        val fixture = filters()
        val title = isHeading() and hasText(text(R.string.browse_books_title))
        rule.onNode(pane(R.string.browse_books_filter_title)).assertExists()
        rule.onNode(title).assertDoesNotExist()
        rule.onNode(hasContentDescription("Book 1", substring = true)).assertDoesNotExist()

        val named = hasText("", substring = true) or hasContentDescription("", substring = true)
        rule.onAllNodes(hasClickAction() and !named).assertCountEquals(0)

        rule.onNode(button(text(R.string.browse_books_filter_close))).performClick()
        rule.waitForIdle()
        assertEquals(listOf("cancelFilters"), fixture.commands)
        fixture.state = listed(3)
        rule.waitForIdle()

        rule.onNode(title).assertExists()
    }

    @Test
    fun `turning the window swaps the sheet and keeps what was typed in it`() {
        val fixture = filters(sheet(EmptyDraft.copy(includedTags = listOf("id Drama"))))
        field(R.string.browse_books_publication_year).performTextInput("1999")
        field(R.string.browse_books_filter_authors_hint).performTextInput("oto")

        fixture.window = IntSize(1194, 834)
        rule.waitForIdle()

        rule.onNode(button(text(R.string.browse_books_filter_close))).assertExists()
        field(R.string.browse_books_publication_year).assertTextEquals("1999")
        field(R.string.browse_books_filter_authors_hint).assertTextEquals("oto")
        found(hasText("Drama") and hasStateDescription(text(R.string.browse_books_tag_included))).assertExists()
        assertTrue(fixture.commands.all { it == "editFilter" })
    }

    @OptIn(ExperimentalComposeUiApi::class)
    @Test
    fun `the focus goes back to the control that opened the sheet`() {
        val fixture = BrowseFixture().also { it.show(rule) }
        rule.runOnIdle { fixture.inputMode.requestInputMode(InputMode.Keyboard) }
        open(text(R.string.browse_books_view_options))
        val sort = text(R.string.browse_books_sort_action, text(R.string.browse_books_sort_most_recent_added))
        dismiss()
        rule.waitForIdle()
        rule.onNode(button(text(R.string.browse_books_view_options))).assertIsFocused()

        open(sort)
        rule.onAllNodes(radio).onLast().performClick()
        rule.waitForIdle()

        rule.onNode(button(sort)).assertIsFocused()
    }

    @Test
    fun `with a screen reader the focus leaves the search field and goes back to the control`() {
        val context = ApplicationProvider.getApplicationContext<Context>()
        val service = context.getSystemService(AccessibilityManager::class.java)
        shadowOf(service).setTouchExplorationEnabled(true)
        BrowseFixture().show(rule)
        rule.onNode(hasSetTextAction()).performTextInput("a")

        open(text(R.string.browse_books_view_options))
        dismiss()
        rule.waitForIdle()
        // The screen reader first puts its own focus on the page.
        rule.mainClock.advanceTimeBy(READER_TIME)
        rule.waitForIdle()

        rule.onNode(button(text(R.string.browse_books_view_options))).assertIsFocused()
    }

    @Test
    fun `dismissing the filter sheet forgets the draft`() {
        val fixture = filters()

        dismiss()
        rule.waitForIdle()

        assertEquals(listOf("cancelFilters"), fixture.commands)
    }

    /** The year field after [away] and a new opening of the sheet, with "1999" typed before. */
    private fun reopened(away: (BrowseFixture, StateRestorationTester) -> Unit) {
        val tester = StateRestorationTester(rule)
        val fixture = BrowseFixture(listed(3).copy(filterSheet = sheet()))
        fixture.show(rule, setContent = { content -> tester.setContent { content() } })
        field(R.string.browse_books_publication_year).performTextInput("1999")
        away(fixture, tester)
        open(text(R.string.browse_books_filter_title))
        fixture.state = listed(3).copy(filterSheet = sheet().copy(optionsRevision = 9u))
        rule.waitUntil { rule.onAllNodes(inFilters()).fetchSemanticsNodes().isNotEmpty() }
        val empty = SemanticsMatcher.expectValue(SemanticsProperties.EditableText, AnnotatedString(""))
        field(R.string.browse_books_publication_year).assert(empty)
    }

    @Test
    fun `after process death the next draft does not show the year typed for the one that is gone`() {
        reopened { fixture, tester ->
            fixture.browse.first = listed(3)
            fixture.owner = Owner()
            tester.emulateSavedInstanceStateRestore()
        }
    }

    @Test
    fun `a cancelled draft leaves no text for the next one`() {
        reopened { fixture, _ ->
            dismiss()
            fixture.state = listed(3)
            rule.waitForIdle()
        }
    }

    @Test
    fun `a rotation keeps the typed year`() {
        val tester = StateRestorationTester(rule)
        val fixture = BrowseFixture(listed(3).copy(filterSheet = sheet()))
        fixture.show(rule, setContent = { content -> tester.setContent { content() } })
        field(R.string.browse_books_publication_year).performTextInput("1999")

        tester.emulateSavedInstanceStateRestore()

        field(R.string.browse_books_publication_year).assertTextEquals("1999")
    }
}
