package com.gatuno.app.shell

import android.os.Bundle
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** What was asked for and not opened yet is kept for the next Activity. */
@RunWith(RobolectricTestRunner::class)
internal class OpenRequestsTest {
    private fun next(asked: Destination?): Destination? {
        val before = OpenRequests()
        asked?.let(before::ask)
        val saved = Bundle().also(before::save)
        return OpenRequests().also { it.restore(saved) }.asked
    }

    @Test
    fun the_downloads_and_the_app_lock_are_asked_for_again() {
        assertEquals(Destination.Library, next(Destination.Library))
        assertEquals(Destination.AppLock, next(Destination.AppLock))
        assertNull(next(null))
    }
}
