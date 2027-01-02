package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperUnit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ids.ImageSource
import com.gatuno.featureapi.unfinished.Unfinished
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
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

/** Scrolls that do not simply end somewhere else, and what is told before the text was moved. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w800dp-h800dp")
class TextReaderScrollTest {
    @get:Rule
    val rule = createComposeRule()

    private fun harness(
        blocks: List<TextBlock> = paragraphs(60),
        start: ReaderPlace = TOP,
    ) = TextReaderHarness(rule, ReaderState.Loaded(textChapter(blocks, start)))

    private val list get() = rule.onNodeWithTag(TEXT_TAG)

    private fun frames() = rule.mainClock.advanceTimeBy(FRAME)

    /** Puts a finger down in the middle, with the clock of the test held. */
    private fun hold() {
        rule.mainClock.autoAdvance = false
        list.performTouchInput { down(center) }
    }

    /** Moves the held finger by [by] pixels in [steps], one frame each. */
    private fun move(
        by: Float,
        steps: Int = 10,
    ) = repeat(steps) {
        list.performTouchInput { moveBy(Offset(0f, by / steps), FRAME) }
        frames()
    }

    private fun lift() {
        // Still, so that no fling follows.
        list.performTouchInput {
            repeat(STILL) { moveBy(Offset.Zero, FRAME) }
            up()
        }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
    }

    /** Far away and long enough to be told, and back in one frame, with the finger lifted at once. */
    private fun awayAndBackAtOnce(away: Float) {
        hold()
        move(away)
        rule.mainClock.advanceTimeBy(TOLD)
        list.performTouchInput {
            moveBy(Offset(0f, -away * 1.2f), FRAME)
            up()
        }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
    }

    private fun size(
        harness: TextReaderHarness,
        dp: Int,
    ) {
        harness.values =
            harness.defaults().copy(
                fontSizeDp = StepperValue(dp.toUByte(), StepperUnit.DENSITY_PIXELS, StepLimit.BETWEEN),
            )
    }

    @Test
    fun a_scroll_away_from_the_start_and_back_in_one_keeps_and_tells_the_start() {
        val harness = harness()
        harness.show()

        hold()
        move(-3_000f)
        move(3_400f)
        lift()

        assertEquals(
            TOP,
            harness.screen.reports
                .last()
                .first,
        )
        size(harness, 28)
        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
    }

    /** A restart of the app (#924): a running scroll is told, and only then the place is stored. */
    @Test
    fun what_a_running_scroll_came_to_is_told_before_the_reports_are_saved() {
        Unfinished.forget()
        val harness = harness()
        harness.show()
        hold()
        move(-3_000f)
        val told = harness.screen.reports.size

        rule.runOnUiThread { CoroutineScope(Dispatchers.Unconfined).launch { Unfinished.settle() } }

        assertEquals(told + 1, harness.screen.reports.size)
        val commands =
            harness.screen.script.commands
                .map { it.name }
        assertTrue(commands.lastIndexOf("flush") > commands.lastIndexOf("textVisible"))
        lift()
    }

    @Test
    fun a_fast_return_to_the_start_is_told_too() {
        val harness = harness()
        harness.show()

        awayAndBackAtOnce(-3_000f)

        assertEquals(
            TOP,
            harness.screen.reports
                .last()
                .first,
        )
    }

    @Test
    fun the_state_saved_while_a_finger_holds_the_text_back_at_its_start_has_the_start() {
        val harness = harness()
        val restoration = StateRestorationTester(rule)
        harness.restoration = restoration
        harness.show()

        hold()
        move(-3_000f)
        move(3_400f)
        rule.mainClock.autoAdvance = true
        restoration.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
    }

    @Test
    fun a_scroll_away_from_the_end_and_back_in_one_keeps_and_tells_the_end() {
        val harness = harness(paragraphs(20))
        harness.show()
        repeat(12) { harness.scroll(0.8f) }
        val end = harness.screen.reports.last()

        hold()
        move(2_000f)
        move(-2_400f)
        lift()

        assertEquals(
            end.second,
            harness.screen.reports
                .last()
                .second,
        )
        size(harness, 28)
        rule.onNodeWithText("Paragraph 19.", substring = true).assertExists()
    }

    @Test
    fun a_fling_that_is_caught_and_dragged_back_to_the_start_tells_the_start() {
        val harness = harness(paragraphs(200))
        harness.show()

        hold()
        move(-600f, steps = 3)
        list.performTouchInput { up() }
        rule.mainClock.advanceTimeBy(FLYING)
        list.performTouchInput { down(center) }
        frames()
        move(30_000f, steps = 20)
        lift()

        assertEquals(
            TOP,
            harness.screen.reports
                .last()
                .first,
        )
        size(harness, 28)
        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
    }

    @Test
    fun a_turn_during_a_scroll_tells_what_it_came_to() {
        val harness = harness()
        harness.show()

        hold()
        move(-3_000f)
        val reported = harness.screen.reports.size
        rule.runOnUiThread { harness.shown = false }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertTrue(harness.screen.reports.size > reported)
        assertTrue(
            harness.screen.reports
                .last()
                .first.block > 5u,
        )
    }

    @Test
    fun a_drag_that_moves_nothing_tells_nothing() {
        val harness = harness()
        harness.show()

        hold()
        move(600f)
        lift()

        assertEquals(1, harness.screen.reports.size)
    }

    @Test
    fun the_place_of_a_chapter_opened_in_its_middle_moves_to_the_middle_of_the_screen() {
        val harness = harness(start = ReaderPlace(20u, 0u.toUShort()))
        harness.show()
        val kept = harness.middle()
        assertNotEquals("Paragraph 20", kept)

        size(harness, 14)

        assertEquals(kept, harness.middle())
    }

    private fun withImage(
        file: CompletableDeferred<String>,
        blocks: List<TextBlock>,
        start: ReaderPlace = TOP,
    ) = harness(blocks, start).also {
        it.prepare = { screen -> screen.imageAnswer = { file.await() } }
        // A loading image never lets the clock rest.
        rule.mainClock.autoAdvance = false
        it.show()
        rule.mainClock.advanceTimeBy(SETTLE)
    }

    private val image: TextBlock = TextBlock.Image(ImageSource("late.png"), "Late")

    @Test
    fun the_first_report_waits_for_an_image_on_the_screen() {
        val file = CompletableDeferred<String>()
        val harness = withImage(file, listOf(image, paragraph("Paragraph 0.")))

        assertEquals(0, harness.screen.reports.size)
        rule.runOnUiThread { file.complete(pictureFile(40, 20)) }
        rule.mainClock.autoAdvance = true
        rule.waitForIdle()

        assertEquals(1, harness.screen.reports.size)
    }

    @Test
    fun a_scroll_before_that_tells_first_where_the_chapter_was_put() {
        val blocks = paragraphs(40).toMutableList<TextBlock>().apply { add(21, image) }
        val harness = withImage(CompletableDeferred(), blocks, ReaderPlace(20u, 0u.toUShort()))
        assertEquals(0, harness.screen.reports.size)

        list.performTouchInput { down(center) }
        move(-60f, steps = 3)
        list.performTouchInput {
            repeat(STILL) { moveBy(Offset.Zero, FRAME) }
            up()
        }
        rule.mainClock.advanceTimeBy(SETTLE)

        val reports = harness.screen.reports
        assertTrue("$reports", reports.size >= 2)
        assertEquals(20u, reports.first().first.block)
        // The first is where the chapter was put and not a scroll: it does not ask for the page.
        assertEquals(reports.size - 1, harness.screen.pagesAsked)
    }

    @Test
    fun a_text_that_a_new_layout_brings_whole_onto_the_screen_tells_its_end_once() {
        val harness = harness(paragraphs(6))
        harness.preferences.script.state =
            harness.defaults().copy(
                fontSizeDp = StepperValue(28u, StepperUnit.DENSITY_PIXELS, StepLimit.AT_UPPER),
            )
        harness.show()
        assertTrue(
            harness.screen.reports
                .single()
                .second.block < 5u,
        )

        size(harness, 14)

        assertEquals(TOP to ReaderPlace(5u, 1000u.toUShort()), harness.screen.reports.last())
        val told = harness.screen.reports.size
        size(harness, 15)
        assertEquals(told, harness.screen.reports.size)
    }

    private companion object {
        const val FRAME = 16L
        const val STILL = 8
        const val FLYING = 100L
        const val SETTLE = 1_000L
        const val TOLD = 300L
    }
}
