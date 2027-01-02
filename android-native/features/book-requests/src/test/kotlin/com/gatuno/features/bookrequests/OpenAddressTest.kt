package com.gatuno.features.bookrequests

import android.app.Activity
import android.app.Application
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ids.LinkTarget
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** `REQ-C4`: what the core gave as a link is viewed. Which addresses are links is tested there. */
@RunWith(RobolectricTestRunner::class)
class OpenAddressTest {
    private val activity = Robolectric.buildActivity(Activity::class.java).get()

    private fun open(address: String): Intent? {
        activity.openAddress(LinkTarget(address))
        return shadowOf(activity).nextStartedActivity
    }

    @Test
    fun `a link is viewed in a task of its own`() {
        val view = checkNotNull(open("https://example.com/a?b=c#e"))

        assertEquals(Intent.ACTION_VIEW, view.action)
        assertEquals("https://example.com/a?b=c#e", view.dataString)
        assertTrue(view.flags and Intent.FLAG_ACTIVITY_NEW_TASK != 0)
    }

    @Test
    fun `with no app for it nothing happens`() {
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).checkActivities(true)

        assertNull(open("https://example.com"))
    }
}
