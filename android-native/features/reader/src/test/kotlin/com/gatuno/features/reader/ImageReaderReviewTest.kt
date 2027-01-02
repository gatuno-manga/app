package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import androidx.compose.ui.test.swipeDown
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.awaitCancellation
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/** Flings, a rebuilt screen, pages that failed, and the fingers (the review of #1018). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1200dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImageReaderReviewTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val harness by lazy { ImageReaderHarness(rule, folder.root) }

    private fun opened(
        startPage: Int = 5,
        pages: Int = 19,
        told: Size? = PAGE,
    ) {
        harness.chapter = harness.chapterOf(pages, startPage, told)
        harness.show()
    }

    private fun top(page: Int) = harness.boundsOf(page).top.value

    private fun heightOf(page: Int) = harness.boundsOf(page).let { it.bottom - it.top }.value

    private fun blurred() =
        rule.onAllNodes(hasTestTag("image-blurhash"), useUnmergedTree = true).fetchSemanticsNodes().size

    private fun retries() = rule.onAllNodesWithText(stringRes(com.gatuno.designsystem.R.string.error_retry))

    private fun doubleTap(at: Offset = Offset(200f, 400f)) {
        harness.list.performTouchInput {
            down(at)
            up()
            advanceEventTime(80)
            down(at)
            up()
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()
    }

    /** Which pages are on the screen and where: it changes for as long as the list moves. */
    private fun shot(): List<Pair<Int, Int>> =
        (0..18).flatMap { page ->
            rule
                .onAllNodes(hasTestTag(pageTag(page)), useUnmergedTree = true)
                .fetchSemanticsNodes()
                .map { page to it.positionInRoot.y.toInt() }
        }

    /** A fling up from page 8 into pages of 400 by 5000, whose files arrive while it runs. */
    private fun flingWhilePagesArrive(told: Size?) {
        val tall = Size(400, 5000)
        (0..18).forEach { harness.sizes[it] = tall }
        val gate = CompletableDeferred<Unit>()
        harness.screen.pageAnswer = {
            if (it.toInt() < 8) gate.await()
            harness.fileOf(it.toInt())
        }
        opened(startPage = 8, told = told)
        harness.scroll(100)
        harness.scroll(-100)
        rule.mainClock.autoAdvance = false
        harness.list.performTouchInput { swipeDown(startY = 100f, endY = 700f, durationMillis = 100) }
        rule.mainClock.advanceTimeBy(100)

        rule.runOnUiThread { gate.complete(Unit) }
        rule.mainClock.advanceTimeBy(100)
        val after = shot()
        rule.mainClock.advanceTimeBy(100)
        val later = shot()
        rule.mainClock.advanceTimeBy(100)

        assertNotEquals(after, later)
        assertNotEquals(later, shot())
    }

    @Test
    fun a_fling_goes_on_when_pages_of_the_told_size_arrive() = flingWhilePagesArrive(Size(400, 5000))

    @Test
    fun a_fling_goes_on_when_the_told_size_was_wrong() = flingWhilePagesArrive(PAGE)

    @Test
    fun a_fling_goes_on_when_no_size_was_told() = flingWhilePagesArrive(null)

    @Test
    fun a_screen_built_again_by_a_new_process_does_not_snap_to_the_top_of_its_page() {
        val tall = Size(400, 3000)
        (0..18).forEach { harness.sizes[it] = tall }
        var gate: CompletableDeferred<Unit>? = null
        harness.screen.pageAnswer = {
            gate?.await()
            harness.fileOf(it.toInt())
        }
        val restoration = StateRestorationTester(rule)
        harness.chapter = harness.chapterOf(19, startPage = 3, told = null)
        restoration.setContent { harness.Content() }
        harness.settle()
        harness.scroll(4_300)
        val before = top(4)
        val reports = harness.reported.toList()

        // The new object opens at the page that was saved, and no file is there yet.
        val arrival = CompletableDeferred<Unit>()
        gate = arrival
        harness.reborn = harness.chapterOf(19, startPage = reports.last(), told = null)
        restoration.emulateSavedInstanceStateRestore()
        harness.settle()
        rule.runOnUiThread { arrival.complete(Unit) }
        harness.settle()

        // The point goes through placeholders a fifth as tall, which costs a pixel or two.
        assertEquals(before, top(4), 5f)
        assertEquals(reports, harness.reported)
    }

    @Test
    fun a_page_whose_size_was_told_has_its_parts_before_its_file() {
        harness.screen.pageAnswer = { awaitCancellation() }

        opened(startPage = 0, pages = 2, told = Size(800, 15_000))

        // The second part of the first page is on the screen's list already.
        val items = rule.onAllNodes(hasTestTag(pageTag(0)), useUnmergedTree = true)
        harness.scroll(900)
        items.assertCountEquals(2)
    }

    @Test
    fun one_retry_loads_every_page_that_failed() {
        var offline = true
        harness.screen.pageAnswer = {
            if (offline && it.toInt() in 5..6) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        opened()
        retries().assertCountEquals(2)

        offline = false
        retries()[0].performClick()
        harness.settle()

        retries().assertCountEquals(0)
        assertEquals(1, harness.picturesOf(5))
        assertEquals(1, harness.picturesOf(6))
    }

    @Test
    fun a_failed_page_loads_by_itself_when_the_reader_object_says_so() {
        var offline = true
        val back = CompletableDeferred<Unit>()
        harness.screen.pageAnswer = {
            if (offline && it.toInt() == 5) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        harness.screen.askPageAgain = {
            back.await()
            true
        }
        opened()
        retries().assertCountEquals(1)

        offline = false
        rule.runOnUiThread { back.complete(Unit) }
        harness.settle()

        retries().assertCountEquals(0)
        assertEquals(1, harness.picturesOf(5))
    }

    @Test
    fun a_wait_for_a_failed_page_ends_when_the_page_leaves_the_range() {
        var cancelled = 0
        harness.screen.pageAnswer = {
            if (it.toInt() == 5) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        harness.screen.askPageAgain = {
            try {
                awaitCancellation()
            } finally {
                cancelled++
            }
        }
        opened()

        harness.list.performScrollToIndex(18)
        harness.settle()

        assertEquals(1, cancelled)
    }

    @Test
    fun a_last_part_of_less_than_a_pixel_and_a_very_wide_page_are_drawn() {
        harness.sizes[0] = Size(1600, 8193)
        harness.sizes[1] = Size(4000, 3)
        opened(startPage = 0, pages = 3, told = null)

        harness.scroll(1_700)

        assertTrue(harness.picturesOf(0) > 0)
        assertEquals(1, harness.picturesOf(1))
    }

    @Test
    fun zoomed_pages_scroll_both_ways_for_a_screen_reader() {
        opened()
        doubleTap()
        val left = harness.boundsOf(5).left.value
        val top = top(5)

        harness.list.performSemanticsAction(SemanticsActions.ScrollBy) { it(50f, 60f) }
        harness.settle()

        assertEquals(left - 50f, harness.boundsOf(5).left.value, 1f)
        assertEquals(top - 60f, top(5), 1f)
    }

    @Test
    fun two_fingers_that_move_together_move_the_pages_once_and_tap_nothing() {
        opened()

        harness.list.performTouchInput {
            down(0, Offset(150f, 500f))
            down(1, Offset(250f, 500f))
            repeat(10) {
                updatePointerBy(0, Offset(0f, -10f))
                updatePointerBy(1, Offset(0f, -10f))
                move()
            }
            advanceEventTime(500)
            up(0)
            up(1)
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()

        assertEquals(-100f, top(5), 2f)
        assertEquals(0, harness.taps)
    }

    @Test
    fun a_finger_added_or_lifted_does_not_move_the_pages() {
        opened()
        harness.list.performTouchInput {
            down(0, Offset(150f, 400f))
            down(1, Offset(250f, 400f))
            updatePointerBy(0, Offset(0f, -1f))
            updatePointerBy(1, Offset(0f, -1f))
            move()
        }
        harness.settle()
        val before = top(5)

        harness.list.performTouchInput {
            down(2, Offset(380f, 780f))
            updatePointerBy(2, Offset(0f, -1f))
            move()
            up(2)
            updatePointerBy(0, Offset(0f, -1f))
            move()
        }
        harness.settle()

        assertEquals(before, top(5), 2f)
    }

    @Test
    fun a_third_finger_that_stays_down_does_not_move_the_pages_either() {
        opened()
        harness.list.performTouchInput {
            down(0, Offset(150f, 400f))
            down(1, Offset(250f, 400f))
            updatePointerBy(0, Offset(0f, -1f))
            updatePointerBy(1, Offset(0f, -1f))
            move()
        }
        harness.settle()
        val before = top(5)

        harness.list.performTouchInput {
            down(2, Offset(380f, 780f))
            updatePointerBy(2, Offset(0f, -1f))
            move()
        }
        harness.settle()

        assertEquals(before, top(5), 2f)
    }

    @Test
    fun a_touch_stops_a_zoom_that_runs() {
        opened()
        rule.mainClock.autoAdvance = false
        harness.list.performTouchInput {
            down(center)
            up()
            advanceEventTime(80)
            down(center)
            up()
        }
        rule.mainClock.advanceTimeBy(80)

        harness.list.performTouchInput { down(center) }
        rule.mainClock.advanceTimeBy(100)
        val stopped = harness.zoom.value
        rule.mainClock.advanceTimeBy(1000)

        assertTrue(stopped > 1f && stopped < 2f)
        assertEquals(stopped, harness.zoom.value, 0f)
    }

    @Test
    fun the_side_a_zoomed_page_was_moved_to_survives_a_rebuild() {
        val restoration = StateRestorationTester(rule)
        harness.chapter = harness.chapterOf(19, startPage = 5)
        restoration.setContent { harness.Content() }
        harness.settle()
        doubleTap()
        harness.list.performSemanticsAction(SemanticsActions.ScrollBy) { it(150f, 0f) }
        harness.settle()
        val left = harness.boundsOf(5).left.value

        restoration.emulateSavedInstanceStateRestore()
        harness.settle()

        assertEquals(left, harness.boundsOf(5).left.value, 1f)
    }

    @Test
    fun a_file_that_decodes_no_more_after_its_size_was_read_is_told() {
        val broken = File(folder.root, "broken").apply { writeText("not a picture") }
        var calls = 0
        harness.screen.pageAnswer = {
            if (it.toInt() == 5 && calls++ > 0) broken.path else harness.fileOf(it.toInt())
        }

        opened()

        assertEquals(listOf("undecodable" to 5u), harness.screen.pageReports)
        retries().assertCountEquals(1)
    }

    @Test
    fun a_zoom_that_brings_another_page_to_the_middle_is_a_move() {
        opened()

        harness.list.performTouchInput {
            val at = Offset(200f, 60f)
            pinch(at - Offset(120f, 0f), at - Offset(60f, 0f), at + Offset(120f, 0f), at + Offset(60f, 0f))
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()

        assertEquals(listOf(6), harness.reported)
    }

    @Test
    fun the_end_is_reported_at_opening_only_once_the_pages_on_screen_have_their_files() {
        (0..2).forEach { harness.sizes[it] = Size(400, 100) }
        val gate = CompletableDeferred<Unit>()
        harness.screen.pageAnswer = {
            gate.await()
            harness.fileOf(it.toInt())
        }
        opened(startPage = 0, pages = 3, told = Size(400, 100))
        assertEquals(emptyList<Int>(), harness.reported)

        rule.runOnUiThread { gate.complete(Unit) }
        harness.settle()

        assertEquals(listOf(2), harness.reported)
    }

    @Test
    fun a_page_that_loads_shows_its_blurhash_and_with_no_told_size_7_by_10() {
        harness.screen.pageAnswer = { awaitCancellation() }
        harness.chapter =
            harness.chapterOf(3, startPage = 0, told = null).let { chapter ->
                chapter.copy(pages = chapter.pages.map { it.copy(blurHash = "LEHV6nWB2yk8pyo0adR*.7kCMdnj") })
            }
        harness.show()

        assertEquals(571f, heightOf(0), 1f)
        assertTrue(blurred() > 0)
    }

    @Test
    fun a_failed_page_is_tall_enough_for_what_it_says() {
        harness.screen.pageAnswer = { throw ReaderPageException.Offline() }

        opened(startPage = 0, pages = 3, told = Size(400, 100))

        assertEquals(240f, heightOf(0), 1f)
    }
}
