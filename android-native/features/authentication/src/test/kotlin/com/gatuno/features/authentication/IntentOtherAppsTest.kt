package com.gatuno.features.authentication

import android.app.Activity
import android.app.Application
import android.content.Intent
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

private const val LINK = "otpauth://totp/Gatuno:reader@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Gatuno"

@RunWith(RobolectricTestRunner::class)
class IntentOtherAppsTest {
    private val activity = Robolectric.buildActivity(Activity::class.java).get()
    private val apps = IntentOtherApps(activity)

    private fun started(): Intent = shadowOf(activity).nextStartedActivity

    @Test
    fun `the link is viewed in a task of its own`() {
        assertTrue(apps.open(LINK))

        val intent = started()
        assertEquals(Intent.ACTION_VIEW, intent.action)
        assertEquals(LINK, intent.dataString)
        assertTrue(intent.flags and Intent.FLAG_ACTIVITY_NEW_TASK != 0)
    }

    @Test
    fun `with no app for the link it answers false`() {
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).checkActivities(true)

        assertFalse(apps.open(LINK))
    }

    @Test
    fun `the text is shared as plain text through the share sheet`() {
        apps.share("a\nb")

        val chooser = started()
        assertEquals(Intent.ACTION_CHOOSER, chooser.action)
        val send = checkNotNull(chooser.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java))
        assertEquals(Intent.ACTION_SEND, send.action)
        assertEquals("text/plain", send.type)
        assertEquals("a\nb", send.getStringExtra(Intent.EXTRA_TEXT))
    }
}
