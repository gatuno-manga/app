package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ffi.TextSpan
import com.gatuno.testing.layoutOf
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private fun TextBlock.Paragraph.text() = spans.joinToString("") { (it as TextSpan.Text).text }

/** The reading ruler (`READ-C20`, `READ-A4`, `READ-A5`). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "w400dp-h800dp")
class TextRulerTest {
    @get:Rule
    val rule = createComposeRule()

    private val harness by lazy { TextReaderHarness(rule, ReaderState.Loaded(textChapter(paragraphs(30)))) }

    private fun show(ruler: ReadingRuler = ReadingRuler.ENABLED) {
        harness.preferences.script.state = harness.defaults().copy(readingRuler = ruler)
        harness.show()
    }

    private val band get() = rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_ruler_semantics))

    private fun bounds() = band.getBoundsInRoot()

    /** 18 sp at 1.6 in the fixture of the values. */
    private val line = 28.8f

    private fun near(
        expected: Float,
        actual: Float,
    ) = assertTrue("$actual, not $expected", kotlin.math.abs(expected - actual) <= 1f)

    private fun act(label: Int) {
        val actions = band.fetchSemanticsNode().config[SemanticsActions.CustomActions]
        rule.runOnUiThread { actions.single { it.label == stringRes(label) }.action() }
        rule.waitForIdle()
    }

    @Test
    fun there_is_no_ruler_while_it_is_off_and_one_as_soon_as_it_is_on() {
        show(ReadingRuler.DISABLED)
        band.assertDoesNotExist()

        harness.values = harness.values.copy(readingRuler = ReadingRuler.ENABLED)

        band.assertExists()
    }

    /** The height of a line of the text as it is drawn, in pixels, which are dp here. */
    private fun drawnLine(): Float {
        val layout = rule.layoutOf(paragraphs(1).single().let { (it as TextBlock.Paragraph).text() })
        return layout.getLineTop(2) - layout.getLineTop(1)
    }

    @Test
    fun the_band_is_one_line_tall_and_grows_with_the_system_text_size() {
        show()
        near(drawnLine(), (bounds().bottom - bounds().top).value)
        val before = drawnLine()

        rule.runOnUiThread { harness.fontScale = 2f }
        rule.waitForIdle()

        assertTrue(drawnLine() > before * 1.5f)
        near(drawnLine(), (bounds().bottom - bounds().top).value)
    }

    @Test
    fun the_actions_move_it_by_one_line() {
        show()
        val start = bounds().top.value

        act(R.string.reader_reading_ruler_down)
        near(start + line, bounds().top.value)
        act(R.string.reader_reading_ruler_up)
        act(R.string.reader_reading_ruler_up)
        near(start - line, bounds().top.value)
    }

    @Test
    fun the_adjustment_of_a_screen_reader_moves_it_by_one_line() {
        show()
        val start = bounds().top.value
        val range = band.fetchSemanticsNode().config[SemanticsProperties.ProgressBarRangeInfo]

        band.performSemanticsAction(SemanticsActions.SetProgress) { it(range.current + range.range.endInclusive / 20) }
        rule.waitForIdle()
        near(start + line, bounds().top.value)
        val after = band.fetchSemanticsNode().config[SemanticsProperties.ProgressBarRangeInfo].current
        band.performSemanticsAction(SemanticsActions.SetProgress) { it(after - 5f) }
        rule.waitForIdle()

        near(start, bounds().top.value)
    }

    @Test
    fun the_user_drags_it_and_the_text_does_not_move() {
        show()
        val start = bounds().top.value
        val reports = harness.screen.reports.size

        band.performTouchInput {
            down(center)
            moveBy(Offset(0f, 60.dp.toPx()))
            moveBy(Offset(0f, 60.dp.toPx()))
            up()
        }
        rule.waitForIdle()

        assertTrue("${bounds().top}, from $start", bounds().top.value > start + 90f)
        assertEquals(reports, harness.screen.reports.size)
    }

    @Test
    fun it_stays_inside_the_page() {
        show()

        repeat(60) { act(R.string.reader_reading_ruler_up) }
        val page = rule.onNodeWithTag(TEXT_TAG).getBoundsInRoot()
        near(page.top.value, bounds().top.value)
        repeat(60) { act(R.string.reader_reading_ruler_down) }

        near(page.bottom.value, bounds().bottom.value)
    }

    @Test
    fun it_keeps_its_share_of_the_page_when_the_screen_turns() {
        show()
        repeat(8) { act(R.string.reader_reading_ruler_down) }
        val page = { rule.onNodeWithTag(TEXT_TAG).getBoundsInRoot() }
        val share = { bounds().top.value / (page().bottom.value - (bounds().bottom - bounds().top).value) }
        val before = share()

        harness.turn()

        assertEquals(before, share(), 0.01f)
    }

    @Test
    fun a_scroll_outside_the_band_moves_the_text() {
        show()
        val start = bounds().top.value

        harness.scroll()

        assertTrue(harness.screen.reports.size >= 2)
        near(start, bounds().top.value)
    }
}
