package com.gatuno.app.shell

import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.ffi.LockStatus
import com.gatuno.featureapi.window.SecureWindows
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner

/** When the window of the app is secure (`LOCK-C8`, `LOCK-G1`). */
@OptIn(ExperimentalCoroutinesApi::class)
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

    private fun follow(
        values: Flow<LockEnabled>,
        status: LockStatus = LockStatus.UNLOCKED,
    ) = runBlocking { locked.follow(values, flowOf(status)) }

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
    fun a_switch_that_reads_off_while_the_app_is_locked_leaves_the_window_secure() {
        for (status in listOf(LockStatus.LOCKED, LockStatus.LOCKED_CANNOT_PROMPT)) {
            follow(flowOf(LockEnabled.DISABLED), status)
            assertTrue(secured)
        }
        follow(flowOf(LockEnabled.DISABLED))
        assertFalse(secured)
        follow(flowOf(LockEnabled.DISABLED), LockStatus.LOCKED)
        assertTrue(secured)
    }

    /** The switch and the status are two streams: a change on the app lock page moves one at a time. */
    @Test
    fun a_change_on_the_app_lock_page_secures_at_once_and_releases_only_when_the_app_is_open() =
        runTest(UnconfinedTestDispatcher()) {
            val enabled = MutableStateFlow(LockEnabled.DISABLED)
            val status = MutableStateFlow(LockStatus.UNLOCKED)
            backgroundScope.launch { locked.follow(enabled, status) }
            assertFalse(secured)

            enabled.value = LockEnabled.ENABLED
            assertTrue("turned on over the open app", secured)
            status.value = LockStatus.LOCKED
            enabled.value = LockEnabled.DISABLED
            assertTrue("off, and the app still covered", secured)
            status.value = LockStatus.UNLOCKED
            assertFalse(secured)
            enabled.value = LockEnabled.ENABLED
            enabled.value = LockEnabled.DISABLED
            assertFalse("turned off over the open app", secured)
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
