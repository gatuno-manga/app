package com.gatuno.app.background

import android.app.ForegroundServiceStartNotAllowedException
import android.app.Notification
import android.content.pm.ServiceInfo
import android.os.Looper
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ServiceController

private const val NOTIFICATION_ID = 7
private const val START_ID = 3

/** A foreground service of the shell over a fake accessor: the notification first, then the wait. */
@RunWith(RobolectricTestRunner::class)
class CoreForegroundServiceTest {
    /** The system builds a service with no argument, so the test's doubles are reached statically. */
    internal class RecordingService : CoreForegroundService({ accessor }) {
        override fun foregroundNotice() =
            ForegroundNotice(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)

        override suspend fun onCommand(
            core: Core,
            startId: Int,
        ) {
            events += "command $startId over ${System.identityHashCode(core)}"
        }

        override fun onInitFailed(
            error: InitException,
            startId: Int,
        ) {
            events += "failed $startId ${error::class.java.simpleName}"
            super.onInitFailed(error, startId)
        }

        override fun onForegroundRefused(startId: Int) {
            events += "refused $startId"
        }
    }

    /** An accessor that notes, each time it is asked, whether the notification was already up. */
    private class WatchingStart(
        private val inner: FakeCoreStart,
    ) : CoreStart by inner {
        override suspend fun awaitCore(): CoreInit {
            events +=
                if (shadowOf(service.get()).lastForegroundNotification !=
                    null
                ) {
                    "wait in foreground"
                } else {
                    "wait in background"
                }
            return inner.awaitCore()
        }
    }

    private val start = FakeCoreStart()

    @Before
    fun setUp() {
        events.clear()
        accessor = WatchingStart(start)
        notification = Notification.Builder(service.get(), "downloads").build()
    }

    private fun idle() = shadowOf(Looper.getMainLooper()).idle()

    @Test
    fun the_notification_is_up_before_the_service_waits_for_the_accessor() {
        service.create().startCommand(0, START_ID)
        idle()

        assertEquals(listOf("wait in foreground"), events)
        val shadow = shadowOf(service.get())
        assertSame(notification, shadow.lastForegroundNotification)
        assertEquals(NOTIFICATION_ID, shadow.lastForegroundNotificationId)
    }

    @Test
    fun the_command_runs_over_the_core_once_the_accessor_answers() {
        val core = FakeCore()
        service.create().startCommand(0, START_ID)
        idle()

        start.answer(CoreInit.Ready(core))
        idle()

        assertEquals(listOf("wait in foreground", "command $START_ID over ${System.identityHashCode(core)}"), events)
    }

    @Test
    fun a_failed_init_ends_the_command_and_runs_nothing() {
        service.create().startCommand(0, START_ID)
        start.answer(CoreInit.Failed(InitException.SecretStoreUnavailable()))
        idle()

        assertEquals(listOf("wait in foreground", "failed $START_ID SecretStoreUnavailable"), events)
        assertTrue(shadowOf(service.get()).isStoppedBySelf)
        assertEquals(0, start.retries)
    }

    @Test
    fun a_refused_foreground_start_ends_the_command_and_never_asks_the_accessor() {
        service.create()
        shadowOf(service.get()).setThrowInStartForeground(ForegroundServiceStartNotAllowedException("background"))

        service.startCommand(0, START_ID)
        start.answer(CoreInit.Ready(FakeCore()))
        idle()

        assertEquals(listOf("refused $START_ID"), events)
        assertTrue(shadowOf(service.get()).isStoppedBySelf)
        assertEquals(0, start.calls)
    }

    @Test
    fun a_start_the_manifest_does_not_allow_is_left_to_crash() {
        service.create()
        shadowOf(service.get()).setThrowInStartForeground(SecurityException("no foregroundServiceType"))

        assertThrows(SecurityException::class.java) { service.startCommand(0, START_ID) }
        assertEquals(0, start.calls)
    }

    @Test
    fun a_destroyed_service_runs_no_command_when_the_accessor_answers_late() {
        service.create().startCommand(0, START_ID)
        idle()

        service.destroy()
        start.answer(CoreInit.Ready(FakeCore()))
        idle()

        assertEquals(listOf("wait in foreground"), events)
    }

    private val service: ServiceController<RecordingService> by lazy {
        Robolectric.buildService(RecordingService::class.java).also { Companion.service = it }
    }

    private companion object {
        val events = mutableListOf<String>()
        lateinit var accessor: CoreStart
        lateinit var notification: Notification
        lateinit var service: ServiceController<RecordingService>
    }
}
