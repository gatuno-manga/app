package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** The page list of the image reader (`READ-C5`, `READ-C6`, `READ-C33`, `READ-C34`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1200dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImageReaderTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val harness by lazy { ImageReaderHarness(rule, folder.root) }

    private fun opened(
        startPage: Int,
        pages: Int = 19,
        told: Size? = PAGE,
    ) {
        harness.chapter = harness.chapterOf(pages, startPage, told)
        harness.show()
    }

    private fun top(page: Int) = harness.boundsOf(page).top.value

    /** Answers page [page] only when the test says so. */
    private fun held(page: Int): CompletableDeferred<Unit> {
        val gate = CompletableDeferred<Unit>()
        harness.screen.pageAnswer = {
            if (it.toInt() == page) gate.await()
            harness.fileOf(it.toInt())
        }
        return gate
    }

    private fun arrive(gate: CompletableDeferred<Unit>) {
        rule.runOnUiThread { gate.complete(Unit) }
        harness.settle()
    }

    @Test
    fun the_list_starts_at_the_page_of_the_chapter_and_reports_none_for_opening_there() {
        opened(startPage = 11)

        assertEquals(0f, top(11), 0f)
        assertEquals(600f, top(12), 0f)
        assertEquals(1, harness.picturesOf(11))
        assertEquals(emptyList<Int>(), harness.reported)
    }

    @Test
    fun the_page_that_crosses_the_middle_is_reported_going_on_and_going_back() {
        opened(startPage = 11)

        // The middle, 400 down, is in page 12 once page 11 moved up by more than 200.
        harness.scroll(199)
        assertEquals(emptyList<Int>(), harness.reported)
        harness.scroll(2)
        harness.scroll(-2)
        harness.scroll(-600)

        assertEquals(listOf(12, 11, 10), harness.reported)
    }

    @Test
    fun a_window_that_changes_its_size_keeps_the_middle_point_and_reports_nothing() {
        opened(startPage = 11)
        harness.scroll(500)
        val before = harness.middleOf(12)
        val reports = harness.reported.toList()

        harness.width = 800
        harness.height = 400
        harness.settle()
        assertEquals(800f, harness.boundsOf(12).let { it.right - it.left }.value, 0f)
        assertEquals(before, harness.middleOf(12), 0.01f)

        harness.width = 400
        harness.height = 800
        harness.settle()
        assertEquals(before, harness.middleOf(12), 0.01f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun a_screen_built_again_is_where_it_was() {
        val restoration = StateRestorationTester(rule)
        harness.chapter = harness.chapterOf(19, startPage = 3)
        restoration.setContent { harness.Content() }
        harness.settle()
        harness.scroll(1300)
        val before = top(5)
        val reports = harness.reported.toList()

        restoration.emulateSavedInstanceStateRestore()
        harness.settle()

        assertEquals(before, top(5), 1f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun a_screen_built_again_turned_keeps_the_middle_point() {
        val restoration = StateRestorationTester(rule)
        harness.chapter = harness.chapterOf(19, startPage = 3)
        restoration.setContent { harness.Content() }
        harness.settle()
        harness.scroll(700)
        val before = harness.middleOf(4)
        val reports = harness.reported.toList()

        harness.width = 800
        harness.height = 400
        restoration.emulateSavedInstanceStateRestore()
        harness.settle()

        assertEquals(before, harness.middleOf(4), 0.01f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun a_real_size_that_arrives_above_the_middle_moves_nothing_on_screen() {
        harness.sizes[11] = Size(400, 1000)
        val gate = held(11)
        opened(startPage = 11)
        harness.scroll(500)
        val before = top(12)
        val reports = harness.reported.toList()
        assertEquals(100f, before, 0f)

        arrive(gate)

        assertEquals(1000f, harness.boundsOf(11).let { it.bottom - it.top }.value, 0f)
        assertEquals(before, top(12), 0f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun the_point_in_the_middle_stays_when_its_own_page_gets_its_real_size() {
        harness.sizes[12] = Size(400, 1200)
        val gate = held(12)
        opened(startPage = 11)
        harness.scroll(500)
        val before = harness.middleOf(12)
        val reports = harness.reported.toList()

        arrive(gate)

        assertEquals(1200f, harness.boundsOf(12).let { it.bottom - it.top }.value, 0f)
        assertEquals(before, harness.middleOf(12), 0.01f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun the_page_opened_at_keeps_its_top_until_the_user_moves() {
        harness.sizes[10] = Size(400, 900)
        harness.sizes[11] = Size(400, 1200)
        val gate = held(11)
        opened(startPage = 11)

        arrive(gate)

        assertEquals(0f, top(11), 0f)
        assertEquals(emptyList<Int>(), harness.reported)
    }

    @Test
    fun at_the_top_of_the_chapter_the_top_stays() {
        harness.sizes[0] = Size(400, 1200)
        val gate = held(0)
        opened(startPage = 1)
        harness.scroll(-600)
        assertEquals(0f, top(0), 0f)

        arrive(gate)

        assertEquals(0f, top(0), 0f)
        assertEquals(listOf(0), harness.reported)
    }

    @Test
    fun the_pages_within_two_screens_are_asked_for_in_both_directions() {
        opened(startPage = 11)

        // From 1600 above page 11 to 1600 under the screen: pages of 600.
        assertEquals((8..14).toList(), harness.asked.distinct().sorted())
    }

    @Test
    fun a_page_that_left_the_range_before_its_load_began_is_not_loaded() {
        val cancelled = mutableListOf<Int>()
        harness.screen.pageAnswer = {
            try {
                awaitCancellation()
            } finally {
                cancelled += it.toInt()
            }
        }
        opened(startPage = 11)
        assertEquals(listOf(11, 10, 12), harness.asked)

        harness.list.performScrollToIndex(0)
        harness.settle()

        assertEquals(listOf(11, 10, 12), cancelled.sortedBy { listOf(11, 10, 12).indexOf(it) })
        assertEquals(listOf(11, 10, 12, 0, 1, 2), harness.asked)
    }

    @Test
    fun the_end_of_a_short_last_page_on_screen_makes_it_the_current_one() {
        harness.sizes[5] = Size(400, 100)
        opened(startPage = 3, pages = 6)
        assertEquals(emptyList<Int>(), harness.reported)

        harness.scroll(2000)

        // The last page is 100 tall: it never reaches the middle.
        assertTrue(top(5) > 400f)
        assertEquals(5, harness.reported.last())
    }

    @Test
    fun a_chapter_whose_end_is_on_the_screen_as_it_opens_is_on_its_last_page() {
        (0..2).forEach { harness.sizes[it] = Size(400, 100) }
        opened(startPage = 0, pages = 3, told = Size(400, 100))

        assertEquals(listOf(2), harness.reported)
    }

    @Test
    fun opening_at_a_short_last_page_reports_no_page_before_it() {
        harness.sizes[5] = Size(400, 100)
        opened(startPage = 5, pages = 6)

        assertEquals(emptyList<Int>(), harness.reported)
    }

    @Test
    fun a_page_the_reader_object_moves_to_is_shown_and_not_reported() {
        opened(startPage = 2)

        harness.chapter = harness.chapterOf(19, startPage = 9)
        harness.settle()

        assertEquals(0f, top(9), 0f)
        assertEquals(emptyList<Int>(), harness.reported)
    }

    @Test
    fun a_scroll_that_stays_on_its_page_is_told_once() {
        opened(startPage = 2)
        assertEquals(0, harness.scrolls)

        harness.scroll(20)
        harness.scroll(20)

        assertEquals(1, harness.scrolls)
        assertEquals(emptyList<Int>(), harness.reported)
    }

    @Test
    fun a_page_the_reader_object_moves_to_is_no_scroll_of_the_user() {
        opened(startPage = 2)

        harness.chapter = harness.chapterOf(19, startPage = 9)
        harness.settle()

        assertEquals(0, harness.scrolls)
        harness.scroll(20)
        assertEquals(1, harness.scrolls)
    }

    @Test
    fun a_page_that_did_not_load_says_which_and_loads_on_retry() {
        var offline = true
        harness.screen.pageAnswer = {
            if (offline && it.toInt() == 11) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        opened(startPage = 11)
        val message = stringRes(R.string.reader_load_page_failed).format(12)
        rule.onNodeWithText(message).assertExists()
        assertEquals(1, harness.asked.count { it == 11 })

        offline = false
        rule.onNodeWithText(stringRes(com.gatuno.designsystem.R.string.error_retry)).performClick()
        harness.settle()

        rule.onNodeWithText(message).assertDoesNotExist()
        assertEquals(1, harness.picturesOf(11))
    }

    @Test
    fun a_file_that_is_gone_is_told_and_asked_for_once_more() {
        var gone = true
        harness.screen.pageAnswer = {
            if (gone && it.toInt() == 11) {
                gone = false
                File(folder.root, "gone").path
            } else {
                harness.fileOf(it.toInt())
            }
        }
        opened(startPage = 11)

        assertEquals(listOf("missing" to 11u), harness.screen.pageReports)
        assertEquals(1, harness.picturesOf(11))
    }

    @Test
    fun a_file_that_is_no_picture_is_told_and_shows_as_failed() {
        val broken = folder.newFile("broken").apply { writeText("not a picture") }
        harness.screen.pageAnswer = { if (it.toInt() == 11) broken.path else harness.fileOf(it.toInt()) }
        opened(startPage = 11)

        assertEquals(listOf("undecodable" to 11u), harness.screen.pageReports)
        rule.onNodeWithText(stringRes(R.string.reader_load_page_failed).format(12)).assertExists()
    }

    @Test
    fun a_tall_page_is_drawn_in_parts_that_join() {
        harness.sizes[0] = Size(800, 15_000)
        harness.sizes[1] = Size(800, 15_000)
        opened(startPage = 0, pages = 2, told = Size(800, 15_000))

        // 400 wide, so 7500 tall; the first part is 2048 rows of 15000, drawn 1024 tall.
        assertEquals(1024f, harness.boundsOf(0).let { it.bottom - it.top }.value, 0f)
        assertEquals(1, harness.picturesOf(0))

        harness.scroll(7_400)

        assertEquals(100f, top(1), 0f)
    }

    @Test
    fun a_reader_that_leaves_the_screen_stops_what_it_asked_for() {
        var cancelled = 0
        harness.screen.pageAnswer = {
            try {
                awaitCancellation()
            } finally {
                cancelled++
            }
        }
        opened(startPage = 11)

        harness.shown = false
        harness.settle()

        assertEquals(3, cancelled)
    }

    @Test
    fun a_page_that_failed_is_asked_for_again_when_it_comes_near_again() {
        harness.screen.pageAnswer = {
            if (it.toInt() == 11) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        opened(startPage = 11)

        harness.list.performScrollToIndex(0)
        harness.settle()
        harness.list.performScrollToIndex(11)
        harness.settle()

        assertEquals(2, harness.asked.count { it == 11 })
    }

    @Test
    fun a_tap_is_the_frames() {
        opened(startPage = 0)

        harness.list.performTouchInput {
            down(Offset(200f, 400f))
            up()
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()

        assertEquals(1, harness.taps)
    }
}
