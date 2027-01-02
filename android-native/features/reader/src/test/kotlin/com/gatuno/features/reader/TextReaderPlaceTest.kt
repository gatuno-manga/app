package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperUnit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ids.ImageSource
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private val TOP = ReaderPlace(0u, 0u.toUShort())

private fun place(
    block: Int,
    thousandths: Int = 0,
) = ReaderPlace(block.toUInt(), thousandths.toUShort())

/** Where the text reader is, what it reports of it and what a new layout keeps (`READ-C30`, `READ-C33`). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w800dp-h800dp")
class TextReaderPlaceTest {
    @get:Rule
    val rule = createComposeRule()

    private fun harness(
        blocks: List<TextBlock> = paragraphs(40),
        start: ReaderPlace = TOP,
    ) = TextReaderHarness(rule, ReaderState.Loaded(textChapter(blocks, start)))

    private fun size(
        harness: TextReaderHarness,
        dp: Int,
    ) = harness.defaults().copy(
        fontSizeDp = StepperValue(dp.toUByte(), StepperUnit.DENSITY_PIXELS, StepLimit.BETWEEN),
    )

    @Test
    fun a_chapter_opens_at_the_top_and_reports_that_once() {
        val harness = harness()
        harness.show()

        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
        assertEquals(1, harness.screen.reports.size)
        assertEquals(
            TOP,
            harness.screen.reports
                .single()
                .first,
        )
        assertTrue(
            harness.screen.reports
                .single()
                .second.block > 0u,
        )
    }

    /** The object moves the chapter to the position another device saved (`READ-C31`, #943). */
    @Test
    fun a_place_the_object_moves_to_is_shown_told_again_and_is_no_scroll() {
        val blocks = paragraphs(40)
        val harness = harness(blocks)
        harness.show()
        rule.onNodeWithText("Paragraph 20.", substring = true).assertDoesNotExist()

        val moved = textChapter(blocks, place(20)).copy(startPage = 5u)
        rule.runOnUiThread { harness.screen.script.state = ReaderState.Loaded(moved) }
        rule.waitForIdle()

        rule.onNodeWithText("Paragraph 20.", substring = true).assertIsDisplayed()
        // It says where it put the chapter, which the object takes for no move.
        assertEquals(2, harness.screen.reports.size)
        assertEquals(
            20u,
            harness.screen.reports
                .last()
                .first.block,
        )
        assertTrue(
            harness.screen.script.commands
                .none { it.name == "pageVisible" || it.name == "scrolled" },
        )

        harness.scroll()
        assertTrue(harness.screen.reports.size > 2)
    }

    /** A finger that drags the text up and stays down, one frame in. */
    private fun startDrag() {
        rule.mainClock.autoAdvance = false
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(center)
            moveBy(Offset(0f, -100f))
        }
        rule.mainClock.advanceTimeByFrame()
        rule.waitForIdle()
    }

    private fun endDrag() {
        rule.mainClock.autoAdvance = true
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            moveBy(Offset(0f, -100f))
            up()
        }
        rule.waitForIdle()
    }

    /** A position of another device must not take the text from under the finger (#943). */
    @Test
    fun a_scroll_is_told_as_it_starts_and_a_move_during_it_keeps_the_place_of_the_finger() {
        val blocks = paragraphs(40)
        val harness = harness(blocks)
        harness.show()

        startDrag()
        // Before the first report of the scroll, which comes after 200 ms.
        assertEquals(1, harness.screen.reports.size)
        assertEquals(
            1,
            harness.screen.script.commands
                .count { it.name == "scrolled" },
        )

        // A state made before the object heard of it.
        val moved = textChapter(blocks, place(20)).copy(startPage = 5u)
        rule.runOnUiThread { harness.screen.script.state = ReaderState.Loaded(moved) }
        endDrag()

        rule.onNodeWithText("Paragraph 20.", substring = true).assertDoesNotExist()
        assertTrue(
            harness.screen.reports
                .last()
                .first.block < 20u,
        )
    }

    @Test
    fun a_chapter_opens_at_the_place_of_the_state() {
        val harness = harness(start = place(20))
        harness.show()

        rule.onNodeWithText("Paragraph 20.", substring = true).assertIsDisplayed()
        rule.onNodeWithText("Chapter 1").assertDoesNotExist()
        assertEquals(listOf(place(20)), harness.screen.reports.map { it.first })
    }

    @Test
    fun a_chapter_opens_in_the_middle_of_a_block() {
        val long = paragraph("word ".repeat(600))
        val harness = harness(listOf(paragraph("Paragraph 0."), long, paragraph("Paragraph 2.")), place(1, 500))
        harness.show()

        val first =
            harness.screen.reports
                .single()
                .first
        assertEquals(1u, first.block)
        assertTrue("$first", first.thousandths.toInt() in 495..505)
    }

    @Test
    fun a_scroll_of_the_user_is_reported_and_moves_the_page_of_the_bars() {
        val harness = harness()
        harness.show()
        harness.screen.page = 4u

        harness.scroll()

        val reports = harness.screen.reports
        assertTrue("$reports", reports.size >= 2)
        assertTrue(reports.last().first.block > 0u || reports.last().first.thousandths > 0u)
        assertTrue(reports.last().first.block < reports.last().second.block)
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(center)
            up()
        }
        rule.waitForIdle()
        // Page 4 of 10.
        rule.onNodeWithText("50% · Chapter 1").assertIsDisplayed()
    }

    /** Seconds under the finger, moving all the time, which it does not leave. */
    private fun dragSlowly() {
        val list = rule.onNodeWithTag(TEXT_TAG)
        list.performTouchInput { down(bottomCenter) }
        repeat(STEPS) {
            list.performTouchInput { moveBy(Offset(0f, -10f), STEP_MILLIS) }
            rule.mainClock.advanceTimeBy(STEP_MILLIS)
        }
    }

    @Test
    fun a_long_scroll_is_reported_at_most_five_times_a_second_and_once_when_it_ends() {
        val harness = harness(paragraphs(200))
        harness.show()
        rule.mainClock.autoAdvance = false
        val began = rule.mainClock.currentTime

        dragSlowly()
        val during = harness.screen.reports.size - 1
        val elapsed = rule.mainClock.currentTime - began
        rule.onNodeWithTag(TEXT_TAG).performTouchInput { up() }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertTrue("$during in $elapsed ms", during in 5..(elapsed / REPORT_EVERY_MILLIS + 1).toInt())
        val after = harness.screen.reports
        assertTrue(after.size - 1 - during >= 1)
        val last = after.last()
        rule.mainClock.advanceTimeBy(1_000)
        assertEquals(last, harness.screen.reports.last())
        assertEquals(after.size, harness.screen.reports.size)
    }

    @Test
    fun a_touch_that_scrolls_nothing_is_no_report() {
        val harness = harness()
        harness.show()

        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(center)
            up()
        }
        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(topCenter)
            moveBy(
                androidx.compose.ui.geometry
                    .Offset(0f, 200f),
            )
            up()
        }
        rule.waitForIdle()

        assertEquals(1, harness.screen.reports.size)
    }

    @Test
    fun a_scroll_by_a_screen_reader_is_reported() {
        val harness = harness()
        harness.show()

        rule.onNodeWithTag(TEXT_TAG).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 500f) }
        rule.waitForIdle()

        assertTrue(harness.screen.reports.size >= 2)
    }

    @Test
    fun a_new_size_of_the_font_keeps_the_middle_paragraph_and_reports_nothing() {
        val harness = harness()
        harness.show()
        repeat(3) { harness.scroll() }
        val kept = harness.middle()
        val reported = harness.screen.reports.size
        assertNotEquals("Paragraph 0", kept)

        for (dp in listOf(28, 14, 28, 19)) {
            harness.values = size(harness, dp)
            assertEquals("at $dp", kept, harness.middle())
        }

        assertEquals(reported, harness.screen.reports.size)
    }

    @Test
    fun a_turn_of_the_screen_keeps_the_middle_paragraph_and_reports_nothing() {
        val harness = harness()
        harness.width = 400.dp
        harness.show()
        repeat(3) { harness.scroll() }
        val kept = harness.middle()
        val reported = harness.screen.reports.size

        harness.turn()

        assertEquals(kept, harness.middle())
        assertEquals(reported, harness.screen.reports.size)
        assertEquals(1, harness.screens.size)
    }

    @Test
    fun a_new_window_size_and_system_font_keep_the_middle_paragraph_and_report_nothing() {
        val harness = harness()
        harness.show()
        repeat(3) { harness.scroll() }
        val kept = harness.middle()
        val reported = harness.screen.reports.size

        rule.runOnUiThread { harness.width = 300.dp }
        rule.waitForIdle()
        assertEquals(kept, harness.middle())
        rule.runOnUiThread { harness.fontScale = 2f }
        rule.waitForIdle()
        assertEquals(kept, harness.middle())

        assertEquals(reported, harness.screen.reports.size)
    }

    @Test
    fun a_new_layout_of_an_unmoved_chapter_stays_at_the_top() {
        val harness = harness()
        harness.show()

        harness.values = size(harness, 28)

        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
        assertEquals(1, harness.screen.reports.size)
    }

    @Test
    fun a_chapter_scrolled_back_to_its_start_stays_there_on_a_new_layout() {
        val harness = harness()
        harness.show()
        harness.scroll()
        repeat(3) { harness.scroll(-0.8f) }
        rule.onNodeWithText("Chapter 1").assertIsDisplayed()

        harness.values = size(harness, 28)

        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
    }

    @Test
    fun an_image_that_gets_its_size_keeps_the_middle_paragraph() {
        val blocks = paragraphs(20).toMutableList()
        blocks.add(10, TextBlock.Image(ImageSource("late.png"), "Late"))
        val harness = harness(blocks, place(12))
        val file = CompletableDeferred<String>()
        harness.show()
        harness.screen.imageAnswer = { file.await() }
        // A loading indicator never lets the clock rest.
        rule.mainClock.autoAdvance = false
        // Up until the image, which is over the opened place, is on the screen.
        rule.onNodeWithTag(TEXT_TAG).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, -250f) }
        rule.mainClock.advanceTimeBy(2_000)
        rule.onNodeWithText("Paragraph 12.", substring = true).assertIsDisplayed()
        val kept = harness.middle()
        val reported = harness.screen.reports.size

        rule.mainClock.autoAdvance = true
        rule.runOnUiThread { file.complete(pictureFile(300, 900)) }
        rule.mainClock.autoAdvance = true
        rule.waitUntil(WAIT) { rule.onAllNodesWithContentDescription("Late").fetchSemanticsNodes().size == 1 }
        rule.waitForIdle()

        assertEquals(kept, harness.middle())
        assertEquals(reported, harness.screen.reports.size)
    }

    @Test
    fun ten_opens_without_a_scroll_report_the_same_place_once_each_at_both_ends_of_the_sizes() {
        val harness = harness(start = place(20, 250))
        harness.show()
        for (dp in listOf(14, 28)) {
            harness.values = size(harness, dp)
            repeat(10) {
                rule.runOnUiThread { harness.open() }
                rule.waitForIdle()
                val reports = harness.screen.reports
                assertEquals("open $it at $dp", 1, reports.size)
                assertEquals(20u, reports.single().first.block)
                val thousandths =
                    reports
                        .single()
                        .first.thousandths
                        .toInt()
                assertTrue("open $it at $dp: $thousandths", thousandths in 230..270)
            }
        }
    }

    @Test
    fun the_end_of_the_text_is_reported_as_the_end() {
        val harness = harness(paragraphs(6))
        harness.show()

        repeat(6) { harness.scroll(0.8f) }

        assertEquals(
            place(5, 1000),
            harness.screen.reports
                .last()
                .second,
        )
    }

    @Test
    fun with_something_under_the_text_the_end_is_still_the_end() {
        val harness = harness(paragraphs(6))
        harness.footer = { Box(Modifier.height(2_000.dp)) { Text("Credits") } }
        harness.show()

        repeat(12) { harness.scroll(0.8f) }

        assertEquals(
            place(5, 1000),
            harness.screen.reports
                .last()
                .second,
        )
        rule.onNodeWithText("Credits").assertExists()
    }

    @Test
    fun a_text_that_is_all_on_the_screen_reports_its_end_at_once() {
        val harness = harness(paragraphs(2))
        harness.show()

        assertEquals(listOf(TOP to place(1, 1000)), harness.screen.reports)
    }

    @Test
    fun a_text_that_is_all_on_the_screen_moves_the_bars_to_the_page_of_the_object() {
        val harness = harness(paragraphs(2))
        harness.prepare = { it.page = 9u }
        harness.show()

        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(center)
            up()
        }
        rule.waitForIdle()

        rule.onNodeWithText("100% · Chapter 1").assertIsDisplayed()
    }

    @Test
    fun once_the_next_chapter_is_asked_for_nothing_is_reported() {
        val harness =
            TextReaderHarness(
                rule,
                ReaderState.Loaded(textChapter(paragraphs(40)).copy(next = ReaderNeighbour.Available(NEXT))),
            )
        harness.show()
        val reported = harness.screen.reports.size

        rule.onNodeWithTag(TEXT_TAG).performTouchInput {
            down(center)
            up()
        }
        rule.waitForIdle()
        rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_next_chapter)).performClick()
        rule.waitForIdle()
        harness.scroll()

        assertEquals(reported, harness.screen.reports.size)
    }

    @Test
    fun a_chapter_left_and_composed_again_reports_nothing_more() {
        val harness = harness()
        harness.show()
        repeat(2) { harness.scroll() }
        val kept = harness.middle()
        val reported = harness.screen.reports.size

        rule.runOnUiThread { harness.shown = false }
        rule.waitForIdle()
        rule.runOnUiThread { harness.shown = true }
        rule.waitForIdle()

        assertEquals(kept, harness.middle())
        assertEquals(reported, harness.screen.reports.size)
    }

    @Test
    fun a_block_of_fifty_thousand_words_scrolls_and_keeps_its_place() {
        val harness = harness(listOf(paragraph("word ".repeat(50_000)), paragraph("Paragraph 1.")), place(0, 500))
        harness.show()

        val first =
            harness.screen.reports
                .single()
                .first
        assertTrue("$first", first.thousandths.toInt() in 498..502)
        // No item holds more text than the list can measure.
        val drawn =
            rule
                .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text))
                .fetchSemanticsNodes()
                .flatMap { it.config[SemanticsProperties.Text] }
        assertTrue(drawn.all { it.length <= LONGEST })
        harness.scroll()
        assertTrue(
            harness.screen.reports
                .last()
                .first.thousandths > first.thousandths,
        )
        harness.values = size(harness, 28)
        harness.values = size(harness, 14)
    }

    private companion object {
        const val STEPS = 100
        const val STEP_MILLIS = 20L
        const val WAIT = 5_000L
        const val LONGEST = 5_000
    }
}
