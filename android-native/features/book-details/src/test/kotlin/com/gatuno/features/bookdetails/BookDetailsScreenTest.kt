package com.gatuno.features.bookdetails

import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsOrder
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsReading
import com.gatuno.core.ffi.BookDetailsSource
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The details of a book on a phone. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BookDetailsScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(state: BookDetailsState = loaded()) = BookDetailsFixture(state).also { it.show(rule) }

    private fun list() = rule.onNode(hasScrollToNodeAction())

    private fun row(number: Int) = rule.onNode(rowOf(number))

    private fun rowOf(number: Int) = hasText("Chapter $number - Part $number") and hasNoScroll

    private fun topOf(button: String) =
        rule
            .onNodeWithContentDescription(button)
            .fetchSemanticsNode()
            .positionInRoot.y

    private val hasNoScroll =
        SemanticsMatcher("is a row") { SemanticsProperties.VerticalScrollAxisRange !in it.config }

    private val offline get() = stringOf(DesignR.string.offline_banner_message)

    private fun stringOf(id: Int) = text(id)

    @Test
    fun `it shows the fields of the book, and the title once`() {
        show()

        rule.onNodeWithText("Red Blade").assertIsDisplayed()
        rule.onAllNodesWithText("Red Blade").assertCountEquals(1)
        rule.onNode(hasText("Red Blade") and isHeading()).assertExists()
        rule.onNodeWithText("Kenji Sato, Aya Mori").assertExists()
        rule.onNodeWithContentDescription("Manga, 120 chapters, 2021").assertExists()
        rule.onNodeWithContentDescription(text(R.string.book_details_tags, "Action, Samurai")).assertExists()
        rule.onNodeWithText("A sword that cuts only what its bearer hates.").assertExists()
        // `BOOK-A6`: no node but the title says it.
        rule.onNode(hasContentDescription("Red Blade", substring = true)).assertDoesNotExist()
    }

    @Test
    fun `what the book does not have is left out`() {
        val bare =
            Book.copy(
                description = " ",
                cover = null,
                authors = emptyList(),
                tags = emptyList(),
                bookType = null,
                publicationYear = null,
                chapterCount = 0u,
            )
        show(loaded(details(emptyList()).copy(book = bare)))

        rule.onNodeWithContentDescription(text(R.string.book_details_chapters_zero)).assertExists()
        rule.onNode(hasContentDescription("Tags", substring = true)).assertDoesNotExist()
        rule.onNodeWithText(text(R.string.book_details_no_chapters)).performScrollTo().assertIsDisplayed()
        rule.onNodeWithText(text(R.string.book_details_books_start_reading)).assertDoesNotExist()
    }

    @Test
    fun `the button opens the reader at the chapter and page of the core`() {
        val fixture = show(loaded(details(primary = BookDetailsPrimary.Start(chapterId(1)))))
        rule.onNodeWithText(text(R.string.book_details_books_start_reading)).performClick()
        assertEquals(listOf<Destination>(Destination.Reader(chapterId(1), null)), fixture.navigator.opened)

        fixture.state = loaded(details(primary = BookDetailsPrimary.Continue(chapterId(2), 11u)))
        rule.onNodeWithText(text(R.string.book_details_books_continue_reading)).performClick()
        assertEquals(Destination.Reader(chapterId(2), null), fixture.navigator.opened.last())

        fixture.state = loaded(details(primary = BookDetailsPrimary.Finished))
        rule.onNodeWithText(text(R.string.book_details_books_continue_reading)).assertDoesNotExist()
    }

    @Test
    fun `a chapter is one button that says how far it was read and opens at its page`() {
        val chapters =
            listOf(
                chapter(1, BookDetailsReading.COMPLETED, openAt = 20),
                chapter(2, BookDetailsReading.READ, openAt = 17),
                chapter(3, BookDetailsReading.STARTED, openAt = 11),
                chapter(4),
            )
        val fixture = show(loaded(details(chapters)))
        val states =
            listOf(
                text(R.string.book_details_chapter_completed),
                text(R.string.book_details_chapter_read),
                text(R.string.book_details_chapter_page, 12),
                text(R.string.book_details_chapter_unread),
            )

        states.forEachIndexed { index, state ->
            list().performScrollToNode(rowOf(index + 1))
            rule.onNode(rowOf(index + 1) and hasText(state) and hasClickAction()).assertHeightIsAtLeast(72.dp)
        }
        row(3).performScrollTo().performClick()

        assertEquals(listOf<Destination>(Destination.Reader(chapterId(3), null)), fixture.navigator.opened)
    }

    @Test
    fun `a chapter still processing is disabled and says why`() {
        val chapters =
            listOf(
                chapter(1).copy(openable = BookDetailsOpenable.PROCESSING),
                chapter(2).copy(openable = BookDetailsOpenable.PROCESSING_FAILED),
                chapter(3),
            )
        val fixture = show(loaded(details(chapters)))
        val reasons =
            listOf(
                R.string.book_details_scraping_status_process_warning,
                R.string.book_details_scraping_status_error_warning,
            )

        reasons.forEachIndexed { index, reason ->
            val said = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, text(reason))
            list().performScrollToNode(rowOf(index + 1))
            rule.onNode(rowOf(index + 1) and said).assertIsNotEnabled().performClick()
        }
        list().performScrollToNode(rowOf(3))
        row(3).assertIsEnabled()

        assertEquals(emptyList<Destination>(), fixture.navigator.opened)
    }

    @Test
    fun `the language is said only when the chapters are in several`() {
        val fixture = show()
        list().performScrollToNode(rowOf(1))
        row(1).assertExists()

        fixture.state = loaded(details(listOf(chapter(1).copy(languageCode = "en-US"), chapter(2))))

        rule
            .onNode(hasContentDescription("Chapter 1 - Part 1, English", substring = true) and hasClickAction())
            .assertExists()
    }

    @Test
    fun `marks that change while the page is open show at once, and it keeps its place`() {
        val fixture = show(loaded(details((1..60).map { chapter(it) })))
        list().performScrollToNode(rowOf(40))

        fixture.state =
            loaded(
                details(
                    (1..60).map {
                        chapter(
                            it,
                            if (it ==
                                40
                            ) {
                                BookDetailsReading.READ
                            } else {
                                BookDetailsReading.UNREAD
                            },
                        )
                    },
                ),
            )

        rule.onNode(rowOf(40) and hasText(text(R.string.book_details_chapter_read))).assertIsDisplayed()
    }

    @Test
    fun `the end of the list asks for one page, and for the next after it came`() {
        val fixture = show(loaded(details((1..30).map { chapter(it) }, BookDetailsPaging.More)))
        assertEquals(emptyList<String>(), fixture.commands)

        list().performScrollToNode(rowOf(27))
        rule.waitForIdle()
        list().performScrollToNode(rowOf(30))
        rule.waitForIdle()
        assertEquals(listOf("loadMore"), fixture.commands)

        fixture.state = loaded(details((1..30).map { chapter(it) }, BookDetailsPaging.LoadingMore))
        rule.waitForIdle()
        fixture.state = loaded(details((1..60).map { chapter(it) }, BookDetailsPaging.More))
        rule.waitForIdle()
        assertEquals(listOf("loadMore"), fixture.commands)

        list().performScrollToNode(rowOf(60))
        rule.waitForIdle()
        assertEquals(listOf("loadMore", "loadMore"), fixture.commands)
    }

    @Test
    fun `a first page shorter than the screen goes on by itself`() {
        val fixture = show(loaded(details((1..2).map { chapter(it) }, BookDetailsPaging.More)))

        assertEquals(listOf("loadMore"), fixture.commands)
    }

    @Test
    fun `the order button says the order and asks for the other, and the controls stay in place`() {
        val fixture = show(loaded(details((1..60).map { chapter(it) })))
        val descending = text(R.string.book_details_order_label, text(R.string.book_details_order_descending))
        list().performScrollToIndex(1)
        val before = topOf(descending)

        rule.onNodeWithContentDescription(descending).performClick()
        rule.waitForIdle()
        val command =
            fixture.screen.script.commands
                .single()
        assertEquals("setOrder" to listOf(BookDetailsOrder.ASCENDING), command.name to command.arguments)

        val ascending = text(R.string.book_details_order_label, text(R.string.book_details_order_ascending))
        val loading = details(emptyList(), BookDetailsPaging.Loading).copy(order = BookDetailsOrder.ASCENDING)
        fixture.state = loaded(loading)
        assertEquals(before, topOf(ascending))
        fixture.state = loaded(loading.copy(chapters = (1..60).map { chapter(it) }, paging = BookDetailsPaging.End))
        assertEquals(before, topOf(ascending))
    }

    @Test
    fun `saved data is said to be saved while the shell does not say it`() {
        val saved = details().copy(bookSource = BookDetailsSource.CACHE)
        val fixture = show(loaded(saved))
        rule.onNodeWithText(offline).assertIsDisplayed()

        fixture.connection(Connection.OFFLINE)
        rule.onNodeWithText(offline).assertDoesNotExist()

        fixture.connection(Connection.ONLINE)
        fixture.state = loaded(details().copy(chaptersSource = BookDetailsSource.CACHE))
        rule.onNodeWithText(offline).assertIsDisplayed()

        fixture.state = loaded()
        rule.onNodeWithText(offline).assertDoesNotExist()
    }

    @Test
    fun `saved data of a throttled server is said to be saved and not offline`() {
        val savedText = stringOf(DesignR.string.saved_banner_message)
        val fixture = show(loaded(details().copy(bookSource = BookDetailsSource.LIMITED)))
        rule.onNodeWithText(savedText).assertIsDisplayed()
        rule.onNodeWithText(offline).assertDoesNotExist()

        fixture.connection(Connection.OFFLINE)
        rule.onNodeWithText(savedText).assertDoesNotExist()

        // With a copy that is there because the server did not answer, one banner says it.
        fixture.connection(Connection.ONLINE)
        val both = details().copy(bookSource = BookDetailsSource.LIMITED, chaptersSource = BookDetailsSource.CACHE)
        fixture.state = loaded(both)
        rule.onNodeWithText(offline).assertIsDisplayed()
        rule.onNodeWithText(savedText).assertDoesNotExist()
    }

    @Test
    fun `the end of the saved chapters is not the end of the book`() {
        val fixture = show(loaded(details(paging = BookDetailsPaging.Cached)))
        val end = text(R.string.book_details_end_of_saved_chapters)
        list().performScrollToNode(hasText(end))
        rule.onNodeWithText(end).assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(listOf("retry"), fixture.commands)

        fixture.state = loaded(details(emptyList(), BookDetailsPaging.Cached))
        rule.onNodeWithText(text(R.string.book_details_no_saved_chapters)).assertExists()
        rule.onNodeWithText(text(R.string.book_details_no_chapters)).assertDoesNotExist()
    }

    @Test
    fun `a page that failed says so with Retry, and the chapters stay`() {
        val failed = BookDetailsPaging.Failed(BookDetailsFailure.Shared(ErrorCode.ServerException()))
        val fixture = show(loaded(details(paging = failed)))
        val more = text(R.string.book_details_more_chapters_failed)
        list().performScrollToNode(hasText(more))
        row(3).assertExists()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(listOf("retry"), fixture.commands)

        fixture.state = loaded(details(emptyList(), failed))
        rule.onNodeWithText(text(R.string.book_details_chapters_failed)).assertExists()
    }

    @Test
    fun `an error of the book has its message, Retry and a way back`() {
        val fixture = show(BookDetailsState.Failed(BookDetailsFailure.Shared(ErrorCode.ServerException())))
        rule.onNodeWithText(text(R.string.book_details_load_failed)).assertIsDisplayed()
        rule
            .onNode(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
            .assertExists()
        rule.onNodeWithText(text(DesignR.string.error_retry)).performClick()
        assertEquals(listOf("retry"), fixture.commands)

        fixture.state = BookDetailsState.Failed(BookDetailsFailure.NotFound)
        rule.onNodeWithText(text(R.string.book_details_not_found)).assertIsDisplayed()
        fixture.state = BookDetailsState.Failed(BookDetailsFailure.Offline)
        rule.onNodeWithText(text(R.string.book_details_not_saved)).assertIsDisplayed()

        rule.onNodeWithContentDescription(text(DesignR.string.page_back)).performClick()
        assertEquals(1, fixture.navigator.backs)
    }

    @Test
    fun `when the user changes, nothing of the one before stays and the book opens again`() {
        val fixture = show(loaded(details(listOf(chapter(1, BookDetailsReading.READ)))))
        fixture.books.first = loaded(details(listOf(chapter(1))))

        fixture.state = SessionEnded
        rule.waitForIdle()

        assertEquals(2, fixture.books.screens.size)
        list().performScrollToNode(rowOf(1))
        rule.onNode(rowOf(1) and hasText(text(R.string.book_details_chapter_unread))).assertExists()
        rule.onNodeWithText(text(R.string.book_details_chapter_read)).assertDoesNotExist()
    }

    @Test
    fun `the bar takes the title when the header is gone, and gives it back`() {
        show(loaded(details((1..60).map { chapter(it) })))
        val back = text(DesignR.string.page_back)

        list().performScrollToIndex(5)
        rule.onAllNodesWithText("Red Blade").assertCountEquals(1)
        val title = rule.onNodeWithText("Red Blade").fetchSemanticsNode().boundsInRoot
        val arrow = rule.onNodeWithContentDescription(back).fetchSemanticsNode().boundsInRoot
        assertTrue("$title is beside $arrow", title.top < arrow.bottom && title.left >= arrow.right)

        list().performScrollToIndex(0)
        rule.onAllNodesWithText("Red Blade").assertCountEquals(1)
        assertTrue(
            rule
                .onNodeWithText("Red Blade")
                .fetchSemanticsNode()
                .boundsInRoot.top > arrow.bottom,
        )
    }

    @Test
    fun `there is no sync control and no button that does nothing yet`() {
        show()

        rule.onNodeWithText(text(R.string.book_details_books_select)).assertDoesNotExist()
        rule.onNodeWithContentDescription(text(R.string.book_details_books_more_options)).assertDoesNotExist()
        rule.onNode(hasContentDescription("sync", substring = true, ignoreCase = true)).assertDoesNotExist()
    }

    @Test
    fun `a recreation keeps the place in a long list`() {
        val fixture = BookDetailsFixture(loaded(details((1..1200).map { chapter(it) })))
        val tester = StateRestorationTester(rule)
        fixture.show(rule) { content -> tester.setContent { content() } }
        list().performScrollToNode(rowOf(700))
        row(700).assertIsDisplayed()

        tester.emulateSavedInstanceStateRestore()

        row(700).assertIsDisplayed()
    }

    @Test
    fun `the page says that it loads, once`() {
        show(BookDetailsState.Loading)

        rule.onNode(hasContentDescription(text(DesignR.string.common_loading))).assertExists()
        rule.onNodeWithContentDescription(text(DesignR.string.page_back)).assertIsDisplayed()
    }

    private fun whole(title: String): Int {
        val bar = rule.onNodeWithContentDescription(text(DesignR.string.page_back)).fetchSemanticsNode().boundsInRoot
        return rule.onAllNodesWithText(title).fetchSemanticsNodes().count { node ->
            // The one of the header is hidden as far as it is under the bar, whose own title is beside the arrow.
            val inBar = node.boundsInRoot.left >= bar.right && node.boundsInRoot.top < bar.bottom
            inBar || node.positionInRoot.y >= bar.bottom
        }
    }

    @Test
    fun `while the page scrolls there are never two whole titles`() {
        show(loaded(details((1..60).map { chapter(it) })))
        val counts =
            List(STEPS) {
                list().performSemanticsAction(SemanticsActions.ScrollBy) { scroll -> scroll(0f, STEP) }
                rule.waitForIdle()
                whole("Red Blade")
            }

        assertEquals(setOf(0, 1), counts.toSet())
        assertEquals(1, counts.last())
    }

    @Test
    fun `nothing moves on the page when the chapters load again and nothing can be opened`() {
        val fixture = show()
        val tab = text(R.string.book_details_books_chapter_count)
        val before = rule.onNodeWithText(tab).fetchSemanticsNode().positionInRoot

        fixture.state = loaded(details(emptyList(), BookDetailsPaging.Loading))
        rule.waitForIdle()

        rule.onNodeWithText("Red Blade").assertIsDisplayed()
        assertEquals(before, rule.onNodeWithText(tab).fetchSemanticsNode().positionInRoot)
    }

    @Test
    fun `chapters that load say so, once`() {
        show(loaded(details(emptyList(), BookDetailsPaging.Loading)))
        val loading = hasContentDescription(text(DesignR.string.common_loading))

        list().performScrollToNode(loading)

        rule.onAllNodes(loading).assertCountEquals(1)
    }

    private companion object {
        const val STEP = 12f
        const val STEPS = 50
    }
}
