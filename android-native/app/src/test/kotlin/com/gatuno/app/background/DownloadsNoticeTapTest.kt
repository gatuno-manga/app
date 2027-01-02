package com.gatuno.app.background

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.MainActivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** A tap on a notification of the downloads opens their page (#986). */
@RunWith(RobolectricTestRunner::class)
class DownloadsNoticeTapTest {
    private val context = ApplicationProvider.getApplicationContext<Context>()
    private val notices = DownloadsNotices(context)

    @Test
    fun the_ongoing_one_and_the_one_a_run_leaves_ask_the_activity_for_the_downloads() {
        val both =
            listOf(notices.ongoing(DownloadsText.Running(1, 2)).notification, notices.result(DownloadsText.Finished(2)))
        both.forEach { notification ->
            val asked = shadowOf(notification.contentIntent)
            assertEquals(true, asked.isActivityIntent)
            assertEquals(ACTION_OPEN_DOWNLOADS, asked.savedIntent.action)
            assertEquals(MainActivity::class.java.name, asked.savedIntent.component?.className)
        }
    }
}
