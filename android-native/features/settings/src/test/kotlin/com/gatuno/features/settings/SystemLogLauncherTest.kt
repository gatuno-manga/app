package com.gatuno.features.settings

import android.app.Activity
import android.app.Application
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.ActivityInfo
import android.content.pm.ApplicationInfo
import android.content.pm.ResolveInfo
import androidx.test.core.app.ApplicationProvider
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

@RunWith(RobolectricTestRunner::class)
class SystemLogLauncherTest {
    private val activity = Robolectric.buildActivity(Activity::class.java).get()
    private val launcher = SystemLogLauncher(activity)
    private val share = Intent(Intent.ACTION_SEND).setType("text/plain")
    private val view = Intent(Intent.ACTION_VIEW).setType("text/plain")

    private fun started(): Intent? = shadowOf(activity).nextStartedActivity

    private fun installMail() {
        val mail = ActivityInfo()
        mail.packageName = "com.example.mail"
        mail.name = "com.example.mail.Compose"
        mail.applicationInfo = ApplicationInfo().apply { packageName = mail.packageName }
        @Suppress("DEPRECATION") // the shadow's one way to answer for an intent without a manifest
        shadowOf(activity.packageManager).addResolveInfoForIntent(share, ResolveInfo().apply { activityInfo = mail })
    }

    @Test
    fun `the share sheet opens over the intent as it was built`() {
        installMail()

        assertTrue(launcher.share(share))

        val chooser = checkNotNull(started())
        assertEquals(Intent.ACTION_CHOOSER, chooser.action)
        val sent = checkNotNull(chooser.getParcelableExtra(Intent.EXTRA_INTENT, Intent::class.java))
        assertTrue(sent.filterEquals(share))
        assertEquals(share.flags, sent.flags)
    }

    @Test
    fun `with no app that receives the logs nothing opens`() {
        assertFalse(launcher.share(share))
        assertNull(started())
    }

    @Test
    fun `the viewer is started with the intent as it was built`() {
        assertTrue(launcher.open(view))
        assertTrue(checkNotNull(started()).filterEquals(view))
    }

    @Test
    fun `with no viewer it answers false`() {
        shadowOf(ApplicationProvider.getApplicationContext<Application>()).checkActivities(true)
        assertFalse(launcher.open(view))
    }

    @Test
    fun `a viewer that does not let others start it is no viewer`() {
        val refusing =
            object : ContextWrapper(activity) {
                override fun startActivity(intent: Intent) = throw SecurityException()
            }
        assertFalse(SystemLogLauncher(refusing).open(view))
    }
}
