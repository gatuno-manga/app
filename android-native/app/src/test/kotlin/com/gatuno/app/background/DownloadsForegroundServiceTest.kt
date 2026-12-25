package com.gatuno.app.background

import android.content.pm.ServiceInfo
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import androidx.work.Configuration
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.testing.WorkManagerTestInitHelper
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.FakeCoreStart
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ServiceController

private const val START_ID = 5

/** The downloads service over a fake accessor and a scripted `Downloads`. */
@RunWith(RobolectricTestRunner::class)
class DownloadsForegroundServiceTest {
    internal class UnderTest : DownloadsForegroundService({ accessor })

    private val start = FakeCoreStart()
    private val downloads = ScriptedDownloads()

    @Before
    fun setUp() {
        accessor = start
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        WorkManagerTestInitHelper.initializeTestWorkManager(context, Configuration.Builder().build())
        start.answer(CoreInit.Ready(FakeCore().also { it.downloads = downloads }))
    }

    private fun idle() = shadowOf(Looper.getMainLooper()).idle()

    private fun service(): ServiceController<UnderTest> = Robolectric.buildService(UnderTest::class.java)

    @Test
    fun the_ongoing_notification_is_up_from_the_start_command() {
        val controller = service()
        controller.create().startCommand(0, START_ID)

        val shadow = shadowOf(controller.get())
        assertNotNull(shadow.lastForegroundNotification)
        assertEquals(DOWNLOADS_NOTIFICATION_ID, shadow.lastForegroundNotificationId)
    }

    @Test
    fun the_manifest_types_the_service_data_sync_and_asks_for_its_permissions() {
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        val component = android.content.ComponentName(context, DownloadsForegroundService::class.java)
        val info = context.packageManager.getServiceInfo(component, 0)
        assertEquals(ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC, info.foregroundServiceType)
        assertEquals(false, info.exported)
        val requested =
            context.packageManager
                .getPackageInfo(context.packageName, android.content.pm.PackageManager.GET_PERMISSIONS)
                .requestedPermissions
                .orEmpty()
                .toSet()
        assertTrue(
            requested.containsAll(
                setOf(
                    "android.permission.POST_NOTIFICATIONS",
                    "android.permission.FOREGROUND_SERVICE",
                    "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
                ),
            ),
        )
    }

    @Test
    fun the_service_runs_the_queue_and_ends_when_rust_says_it_is_done() {
        val controller = service()
        controller.create().startCommand(0, START_ID)
        idle()
        assertEquals(listOf("runQueue"), downloads.calls)

        downloads.finish(QueueEnd.DRAINED)
        idle()

        assertTrue(shadowOf(controller.get()).isStoppedBySelf)
    }

    @Test
    fun a_second_start_leaves_the_live_run_alone_and_the_service_ends_with_that_run() {
        val controller = service()
        controller.create().startCommand(0, START_ID)
        idle()
        controller.startCommand(0, START_ID + 1)
        idle()

        assertEquals(listOf("runQueue"), downloads.calls)
        assertFalse(shadowOf(controller.get()).isStoppedBySelf)

        downloads.finish(QueueEnd.DRAINED)
        idle()

        assertTrue(shadowOf(controller.get()).isStoppedBySelf)
    }

    @Test
    fun a_run_the_session_changed_under_hands_the_queue_to_workmanager() {
        val controller = service()
        controller.create().startCommand(0, START_ID)
        downloads.workNow = Work.PENDING
        downloads.finish(QueueEnd.SESSION_CHANGED)
        idle()

        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        val works = WorkManager.getInstance(context).getWorkInfosForUniqueWork(DOWNLOADS_WORK_NAME).get()
        assertEquals(1, works.size)
        assertTrue(shadowOf(controller.get()).isStoppedBySelf)
    }

    @Test
    fun a_stop_that_is_not_the_time_limit_hands_nothing_over() {
        val controller = service()
        controller.create().startCommand(0, START_ID)
        downloads.workNow = Work.PENDING
        downloads.finish(QueueEnd.STOPPED)
        idle()

        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        assertEquals(
            0,
            WorkManager
                .getInstance(context)
                .getWorkInfosForUniqueWork(DOWNLOADS_WORK_NAME)
                .get()
                .size,
        )
        assertTrue(shadowOf(controller.get()).isStoppedBySelf)
    }

    @Test
    fun a_timeout_stops_the_run_and_hands_the_rest_to_workmanager() {
        val controller = service()
        controller.create().startCommand(0, START_ID)
        idle()

        controller.get().onTimeout(START_ID, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)

        assertEquals(listOf("runQueue", "stop"), downloads.calls)
        assertTrue(shadowOf(controller.get()).isForegroundStopped)
        val context = ApplicationProvider.getApplicationContext<android.content.Context>()
        // A Worker enqueued before the run is over would find it busy and end.
        assertEquals(
            0,
            WorkManager
                .getInstance(context)
                .getWorkInfosForUniqueWork(DOWNLOADS_WORK_NAME)
                .get()
                .size,
        )

        downloads.workNow = Work.PENDING
        downloads.finish(QueueEnd.STOPPED)
        idle()

        assertTrue(shadowOf(controller.get()).isStoppedBySelf)
        val works = WorkManager.getInstance(context).getWorkInfosForUniqueWork(DOWNLOADS_WORK_NAME).get()
        assertEquals(1, works.count { it.state == WorkInfo.State.ENQUEUED || it.state == WorkInfo.State.RUNNING })
    }

    internal companion object {
        lateinit var accessor: CoreStart
    }
}
