package com.gatuno.app.shell

import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.featureapi.window.SecureWindows
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** When the window of the app is secure (`LOCK-C8`, `LOCK-G1`). */
@RunWith(RobolectricTestRunner::class)
internal class LockedWindowTest {
    private val window =
        Robolectric
            .buildActivity(ComponentActivity::class.java)
            .setup()
            .get()
            .window
    private val secured get() = window.attributes.flags and FLAG_SECURE != 0
    private val locked = LockedWindow(window)

    private fun follow(values: Flow<LockEnabled>) = runBlocking { locked.follow(values) }

    @Test
    fun the_window_is_secure_before_the_core_said_anything() = assertTrue(secured)

    @Test
    fun it_follows_the_switch_of_the_lock_and_not_the_number_of_answers() {
        follow(flowOf(LockEnabled.ENABLED, LockEnabled.ENABLED))
        assertTrue(secured)
        follow(flowOf(LockEnabled.DISABLED, LockEnabled.DISABLED))
        assertFalse(secured)
        follow(flowOf(LockEnabled.ENABLED, LockEnabled.ENABLED))
        assertTrue(secured)
        follow(flowOf(LockEnabled.DISABLED))
        assertFalse(secured)
    }

    @Test
    fun a_core_that_refuses_or_ends_leaves_the_window_secure() {
        follow(flow { throw ErrorCode.ChangingServer() })
        assertTrue(secured)
        follow(
            flow {
                emit(LockEnabled.ENABLED)
                throw ErrorCode.ChangingServer()
            },
        )
        assertTrue(secured)
    }

    @Test
    fun a_page_that_needs_a_secure_window_keeps_it_when_the_lock_is_turned_off() {
        val page = SecureWindows.hold(window)
        follow(flowOf(LockEnabled.DISABLED))
        assertTrue(secured)
        page.release()
        assertFalse(secured)
    }
}
