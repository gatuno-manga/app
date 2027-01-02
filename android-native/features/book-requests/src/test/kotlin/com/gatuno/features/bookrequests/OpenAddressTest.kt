package com.gatuno.features.bookrequests

import android.app.Activity
import android.app.Application
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** `REQ-C4`: the user typed the address, so it may be anything. */
@RunWith(RobolectricTestRunner::class)
class OpenAddressTest {
    private val activity = Robolectric.buildActivity(Activity::class.java).get()

    private fun open(address: String): Intent? {
        activity.openAddress(address)
        return shadowOf(activity).nextStartedActivity
    }

    @Test
    fun `a web address is viewed in a task of its own`() {
        val view = checkNotNull(open(" https://example.com/a?b=c d#e "))

        assertEquals(Intent.ACTION_VIEW, view.action)
        assertEquals("https://example.com/a?b=c d#e", view.dataString)
        assertTrue(view.flags and Intent.FLAG_ACTIVITY_NEW_TASK != 0)
    }

    @Test
    fun `a scheme in capitals is one the system knows`() {
        assertEquals("http://example.com", open("HTTP://example.com")?.dataString)
    }

    @Test
    fun `what is no web address opens nothing`() {
        val others =
            listOf(
                "",
                "example.com",
                "https://",
                "https:example",
                "://x",
                "file:///sdcard/a",
                "content://a/b",
                "intent://a#Intent;end",
            )
        others.forEach { assertNull(it, open(it)) }
    }

    @Test
    fun `with no app for it nothing happens`() {
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).checkActivities(true)

        assertNull(open("https://example.com"))
    }
}
