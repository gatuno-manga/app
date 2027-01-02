package com.gatuno.app

import android.app.Activity
import android.view.WindowManager.LayoutParams.FLAG_SECURE
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** The window is secure from `onCreate`, so before any frame, whatever the core says later (`LOCK-C8`). */
@RunWith(RobolectricTestRunner::class)
class MainActivityWindowTest {
    private val Activity.secured get() = window.attributes.flags and FLAG_SECURE != 0

    @Test
    fun the_window_is_secure_before_the_first_frame_and_so_is_that_of_the_next_activity() {
        val first = Robolectric.buildActivity(MainActivity::class.java).create()
        assertTrue(first.get().secured)

        val second = Robolectric.buildActivity(MainActivity::class.java).create()
        assertNotSame(first.get().window, second.get().window)
        assertTrue(second.get().secured)
    }
}
