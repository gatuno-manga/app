package com.gatuno.app

import android.content.Intent
import android.os.Bundle
import com.gatuno.app.background.ACTION_OPEN_DOWNLOADS
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** A tap on the notification of the downloads, until the shell opens them (#986). */
@RunWith(RobolectricTestRunner::class)
class MainActivityNoticeTest {
    private val tap = Intent(ACTION_OPEN_DOWNLOADS)

    private fun started(intent: Intent) = Robolectric.buildActivity(MainActivity::class.java, intent)

    /** The Activity that comes after [before], which was waiting for the unlock or had opened everything. */
    private fun after(
        before: MainActivity,
        intent: Intent,
    ): MainActivity {
        val saved = Bundle()
        before.requests.save(saved)
        return started(intent).create(saved).get()
    }

    @Test
    fun one_that_waits_for_the_unlock_is_asked_for_by_the_next_activity_too() {
        val first = started(tap).create().get()
        assertEquals(Destination.Library, first.requests.asked)

        val second = after(first, tap)
        assertEquals(Destination.Library, second.requests.asked)
    }

    @Test
    fun one_that_came_to_an_activity_that_is_open_is_kept_as_well() {
        val first = started(Intent()).create()
        assertNull(first.get().requests.asked)
        first.newIntent(tap)

        assertEquals(Destination.Library, after(first.get(), Intent()).requests.asked)
    }

    @Test
    fun one_that_was_opened_is_not_asked_for_again() {
        val first = started(tap).create().get()
        first.requests.take()

        assertNull(after(first, tap).requests.asked)
    }

    @Test
    fun one_from_the_recent_apps_is_old() {
        val again = Intent(tap).addFlags(Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY)
        assertNull(
            started(again)
                .create()
                .get()
                .requests.asked,
        )
    }
}
