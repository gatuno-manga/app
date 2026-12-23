package com.gatuno.app.startup

import android.view.View
import androidx.activity.ComponentActivity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** The system splash stays while the start is pending: the first frame of the content is held. */
@RunWith(RobolectricTestRunner::class)
class SplashGateTest {
    private val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()

    /** Asks the content for its next frame; true when a listener held it back. */
    private fun frameIsHeld(): Boolean =
        activity.findViewById<View>(android.R.id.content).viewTreeObserver.dispatchOnPreDraw()

    @Test
    fun the_first_frame_is_held_while_starting_and_let_through_after() {
        var starting = true
        activity.keepSplashWhile { starting }

        assertTrue(frameIsHeld())
        assertTrue(frameIsHeld())
        starting = false
        assertFalse(frameIsHeld())
    }

    @Test
    fun the_gate_asks_no_more_once_a_frame_went_through() {
        var asked = 0
        activity.keepSplashWhile {
            asked += 1
            false
        }

        frameIsHeld()
        frameIsHeld()

        assertEquals(1, asked)
    }
}
