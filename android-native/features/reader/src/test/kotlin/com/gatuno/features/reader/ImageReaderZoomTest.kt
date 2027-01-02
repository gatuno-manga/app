package com.gatuno.features.reader

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.pinch
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** Zoom and pan of the image reader (`READ-C7`, `READ-C8`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1200dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImageReaderZoomTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val harness by lazy { ImageReaderHarness(rule, folder.root) }

    private fun opened(startPage: Int = 5) {
        harness.chapter = harness.chapterOf(19, startPage)
        harness.show()
    }

    private val pageWidth get() = harness.boundsOf(5).let { it.right - it.left }.value

    private fun doubleTap(at: Offset) {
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

    /** Two fingers [from] pixels each side of the middle, moved to [to] each side. */
    private fun pinch(
        from: Float,
        to: Float,
    ) {
        harness.list.performTouchInput {
            val at = Offset(200f, 400f)
            pinch(
                start0 = at - Offset(from, 0f),
                end0 = at - Offset(to, 0f),
                start1 = at + Offset(from, 0f),
                end1 = at + Offset(to, 0f),
            )
        }
        rule.mainClock.advanceTimeBy(1000)
        harness.settle()
    }

    @Test
    fun a_double_tap_goes_to_200_percent_around_the_point_and_back() {
        opened()
        val at = Offset(100f, 300f)

        doubleTap(at)

        assertEquals(800f, pageWidth, 0f)
        // What was under the finger, 100 right and 300 down in the page, is under it still.
        assertEquals(-100f, harness.boundsOf(5).left.value, 1f)
        assertEquals(-300f, harness.boundsOf(5).top.value, 1f)
        assertEquals(0, harness.taps)

        doubleTap(at)

        assertEquals(400f, pageWidth, 0f)
        assertEquals(0f, harness.boundsOf(5).left.value, 0f)
        assertEquals(0f, harness.boundsOf(5).top.value, 1f)
    }

    @Test
    fun a_pinch_zooms_and_stays_outside_the_snap() {
        opened()

        pinch(50f, 100f)

        assertEquals(harness.zoom.value * 400f, pageWidth, 1f)
        assertEquals(2f, harness.zoom.value, 0.2f)
    }

    @Test
    fun a_pinch_released_near_100_percent_snaps_to_it() {
        opened()

        pinch(100f, 107f)

        assertEquals(1f, harness.zoom.value, 0f)
        assertEquals(400f, pageWidth, 0f)
    }

    @Test
    fun the_zoom_stays_between_50_and_400_percent() {
        opened()

        pinch(20f, 190f)
        assertEquals(4f, harness.zoom.value, 0f)
        assertEquals(1600f, pageWidth, 0f)

        pinch(190f, 10f)
        assertEquals(0.5f, harness.zoom.value, 0f)
        assertEquals(200f, pageWidth, 0f)
        assertEquals(100f, harness.boundsOf(5).left.value, 0f)
    }

    @Test
    fun a_zoomed_page_moves_to_the_side_and_down_at_once() {
        opened()
        doubleTap(Offset(200f, 400f))
        val left = harness.boundsOf(5).left.value
        val top = harness.boundsOf(5).top.value

        harness.list.performTouchInput {
            down(Offset(300f, 500f))
            repeat(10) { moveBy(Offset(-15f, -15f)) }
            advanceEventTime(500)
            up()
        }
        harness.settle()

        assertEquals(true, harness.boundsOf(5).left.value < left - 50f)
        assertEquals(true, harness.boundsOf(5).top.value < top - 50f)
    }

    @Test
    fun a_zoomed_page_does_not_move_past_its_edges() {
        opened()
        doubleTap(Offset(200f, 400f))

        repeat(3) {
            harness.list.performTouchInput {
                down(Offset(380f, 400f))
                repeat(10) { moveBy(Offset(-40f, 0f)) }
                advanceEventTime(500)
                up()
            }
            harness.settle()
        }

        assertEquals(400f, harness.boundsOf(5).right.value, 1f)

        // What was asked past the edge is not owed: the way back moves at once.
        harness.list.performTouchInput {
            down(Offset(20f, 400f))
            repeat(10) { moveBy(Offset(10f, 0f)) }
            advanceEventTime(500)
            up()
        }
        harness.settle()

        assertEquals(true, harness.boundsOf(5).right.value > 450f)
    }

    @Test
    fun a_screen_that_widens_never_shows_past_the_edge_of_a_zoomed_page() {
        opened()
        doubleTap(Offset(399f, 400f))
        assertEquals(400f, harness.boundsOf(5).right.value, 2f)

        // Wider than the column: the point that was in the middle would leave a gap at the side.
        harness.width = 1000
        harness.settle()

        assertEquals(1000f, harness.boundsOf(5).right.value, 1f)
    }
}
