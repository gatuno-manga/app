package com.gatuno.app

import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import com.gatuno.app.background.NotificationPermissionAsk
import com.gatuno.app.background.ScriptedDownloads
import com.gatuno.app.shell.FakeTable
import com.gatuno.app.shell.NAV
import com.gatuno.app.shell.OWN_SANDBOX
import com.gatuno.app.shell.ShellFixture
import com.gatuno.app.shell.shownTexts
import com.gatuno.app.startup.FakeAppDataCleaner
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.app.startup.FakeLogExport
import com.gatuno.app.startup.Startup
import com.gatuno.core.device.ElapsedRealtime
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.AppThemeListener
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.CoverBasis
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakePreferences
import com.gatuno.testing.fakes.FakeSubscription
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowLooper

/** How the content of the Activity is put together: what the gate of a return holds back (#431). */
@RunWith(RobolectricTestRunner::class)
@Config(instrumentedPackages = [OWN_SANDBOX])
internal class AppContentTest {
    private val fixture = ShellFixture()
    private val downloads = ScriptedDownloads(workNow = Work.PENDING)
    private var requests = 0
    private var now = Lifecycle(AppState.FOREGROUND, ElapsedRealtime(1uL))
    private val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()

    private object DarkTheme : FakePreferences() {
        override fun subscribeAppTheme(listener: AppThemeListener): Subscription {
            listener.value(AppTheme.DARK)
            return FakeSubscription()
        }
    }

    @Before
    fun newProcess() = NotificationPermissionAsk.reset()

    /** Compose has one frame dispatcher for the process: a frame still asked for would stop those of the next test. */
    @After
    fun leaveNoFrame() {
        controller.close()
        ShadowLooper.idleMainLooper()
    }

    private fun settle() = ShadowLooper.idleMainLooper()

    private fun show(cover: Cover) {
        fixture.app.current = state(cover)
        val core = fixture.core as FakeCore
        core.preferences = DarkTheme
        core.downloads = downloads
        val ask = NotificationPermissionAsk(isGranted = { false }, request = { requests += 1 })
        val start = FakeCoreStart().apply { answer(CoreInit.Ready(core)) }
        AppContent(controller.get(), AppParts(fixture.registry, ask, FakeTable) { now })
            .show(Startup(start, FakeLogExport(), FakeAppDataCleaner()))
        settle()
    }

    private fun state(cover: Cover) = NAV.copy(cover = cover, coverBasis = CoverBasis.AsOf(now))

    private fun tell(cover: Cover) {
        fixture.app.tell(state(cover))
        settle()
    }

    /** Away and back: the core has not handled the return. */
    private fun comeBack() {
        controller.pause().stop()
        now = Lifecycle(AppState.FOREGROUND, ElapsedRealtime(90_000uL))
        controller.restart().start().resume()
        settle()
    }

    @Test
    fun a_return_shows_nothing_before_the_answer_of_the_core_and_then_the_app() {
        show(Cover.CLEAR)
        assertTrue(SCREEN in shownTexts())
        comeBack()
        assertEquals(emptyList<String>(), shownTexts())

        tell(Cover.CLEAR)
        assertTrue(SCREEN in shownTexts())
    }

    @Test
    fun the_question_for_notifications_waits_until_the_app_is_shown() {
        show(Cover.LOCKED)
        assertEquals("asked over the lock cover", 0, requests)

        tell(Cover.CLEAR)
        assertEquals(1, requests)
    }

    @Test
    fun the_question_for_notifications_waits_for_the_answer_to_a_return() {
        downloads.workNow = Work.IDLE
        show(Cover.CLEAR)
        controller.pause().stop()
        downloads.workNow = Work.PENDING
        now = Lifecycle(AppState.FOREGROUND, ElapsedRealtime(90_000uL))
        controller.restart().start().resume()
        settle()
        assertEquals("asked before the answer", 0, requests)

        tell(Cover.CLEAR)
        assertEquals(1, requests)
    }

    private fun secure() =
        controller
            .get()
            .window.attributes.flags and FLAG_SECURE != 0

    @Test
    fun the_window_is_secure_while_the_lock_is_on() {
        show(Cover.CLEAR)
        assertTrue(secure())
    }

    @Test
    fun the_window_follows_the_switch_of_the_lock() {
        fixture.app.lockEnabled = LockEnabled.DISABLED
        show(Cover.CLEAR)
        assertFalse("secure with the lock off", secure())

        fixture.app.tellLockEnabled(LockEnabled.ENABLED)
        settle()
        assertTrue("not secure with the lock turned on", secure())

        fixture.app.tellLockEnabled(LockEnabled.DISABLED)
        settle()
        assertFalse("secure with the lock turned off", secure())
    }

    private companion object {
        const val SCREEN = "screen Home"
    }
}
