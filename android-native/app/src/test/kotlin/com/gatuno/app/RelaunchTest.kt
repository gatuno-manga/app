package com.gatuno.app

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

private const val CLEARED_TASK = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK

/** The restart of the app by itself, and what the next Activity is given (#924). */
@RunWith(RobolectricTestRunner::class)
class RelaunchTest {
    private val done = mutableListOf<String>()

    /** The intent the Activity started anew with; the process ended after it was sent. */
    private fun relaunched(state: Bundle?): Intent {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        var sent: Intent? = null
        activity.relaunch(state) {
            sent = shadowOf(activity).nextStartedActivity
            done += "ended"
        }
        return requireNotNull(sent)
    }

    private fun opened(with: Intent) = Robolectric.buildActivity(Activity::class.java, with).setup().get()

    private val typed = Bundle().apply { putString("typed", "https://example.com") }

    @Test
    fun `it starts the app anew in a cleared task and then ends the process`() {
        val intent = relaunched(state = null)

        assertEquals(CLEARED_TASK, intent.flags and CLEARED_TASK)
        assertEquals(listOf("ended"), done)
        assertNull(opened(intent).carriedState())
    }

    @Test
    fun `the saved state is given to the next Activity once`() {
        val intent = relaunched(typed)
        val again = Intent(intent)

        assertEquals("https://example.com", opened(intent).carriedState()?.getString("typed"))
        assertNull(opened(again).carriedState())
    }

    @Test
    fun `state that another app sends is not taken`() {
        val forged = relaunched(typed).putExtra("com.gatuno.app.relaunch.PROOF", "guessed")

        assertNull(opened(forged).carriedState())
        assertNotNull(forged.getBundleExtra("com.gatuno.app.relaunch.STATE"))
    }
}
