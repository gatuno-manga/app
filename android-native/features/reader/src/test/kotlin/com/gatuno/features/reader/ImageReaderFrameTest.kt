package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.ReaderPageException
import com.gatuno.featureapi.window.HiddenSystemBars
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import com.gatuno.designsystem.R as DesignR

/** The pages inside the frame: the bars stay within reach of a screen reader (`READ-A6`, `READ-G8`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1200dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImageReaderFrameTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val harness by lazy { ImageReaderHarness(rule, folder.root) }

    private val showControls get() = stringRes(R.string.reader_reading_show_controls)
    private val back get() = stringRes(DesignR.string.error_back)

    private fun opened() {
        harness.framed = true
        harness.chapter = harness.chapterOf(19, startPage = 5)
        harness.show()
    }

    private fun pressShowControls() {
        rule.onNodeWithContentDescription(showControls).assertIsDisplayed()
        rule.onNodeWithContentDescription(showControls).performSemanticsAction(SemanticsActions.OnClick) { it() }
        harness.settle()
    }

    private fun doubleTap() {
        harness.list.performTouchInput {
            down(Offset(200f, 400f))
            up()
            advanceEventTime(80)
            down(Offset(200f, 400f))
            up()
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()
    }

    @Test
    fun with_pages_on_screen_and_the_bars_hidden_a_screen_reader_brings_them_back() {
        opened()
        assertEquals(1, harness.picturesOf(5))

        pressShowControls()

        rule.onNodeWithContentDescription(back).assertIsDisplayed()
    }

    @Test
    fun zoomed_pages_and_a_failed_one_leave_the_way_to_the_bars() {
        harness.screen.pageAnswer = {
            if (it.toInt() == 5) throw ReaderPageException.Offline()
            harness.fileOf(it.toInt())
        }
        opened()
        doubleTap()

        pressShowControls()

        rule.onNodeWithContentDescription(back).assertIsDisplayed()
    }

    private val systemBarsHidden get() = HiddenSystemBars.isHidden(checkNotNull(harness.window))

    /** The immersive frames of #472: no bar of the reader, and none of the system over a page. */
    @Test
    fun the_system_bars_are_hidden_with_the_bars_of_the_reader_and_come_back_with_them() {
        opened()
        assertTrue(systemBarsHidden)

        pressShowControls()
        assertFalse(systemBarsHidden)
    }

    @Test
    fun a_reader_that_leaves_gives_the_system_bars_back() {
        opened()

        harness.shown = false
        harness.settle()

        assertFalse(systemBarsHidden)
    }

    @Test
    fun a_page_has_no_name_and_nothing_to_say() {
        opened()

        val named =
            SemanticsMatcher("has a name") {
                SemanticsProperties.ContentDescription in it.config || SemanticsProperties.Text in it.config
            }
        rule
            .onAllNodes(
                named and hasAnyAncestor(hasTestTag(PAGE_LIST_TAG)),
                useUnmergedTree = true,
            ).fetchSemanticsNodes()
            .let { assertEquals(0, it.size) }
    }

    @Test
    fun a_double_tap_on_a_page_zooms_and_shows_no_bars() {
        opened()

        doubleTap()

        assertEquals(2f, harness.zoom.value, 0f)
        rule.onNodeWithContentDescription(back).assertDoesNotExist()
    }
}
