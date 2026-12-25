package com.gatuno.devicetests

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * The time limit the system gives a `dataSync` service from API 35 (#762), six hours a day,
 * shortened here to seconds. The system calls `onTimeout` itself, and ends an app whose service
 * is still up a few seconds later.
 */
@RunWith(AndroidJUnit4::class)
class DownloadsTimeLimitTest {
    @get:Rule
    internal val device = DownloadsDevice()
    private val app get() = device.app

    @Before
    fun shortenTheLimit() {
        app.shell("device_config put $LIMIT $LIMIT_MILLIS")
        app.shell("device_config put $GRACE $GRACE_MILLIS")
        app.allowNotifications()
        device.api.hold()
    }

    @After
    fun restoreTheLimit() {
        app.shell("device_config delete $LIMIT")
        app.shell("device_config delete $GRACE")
    }

    @Test
    fun atTheLimitTheServiceStopsAndTheWorkerRunsTheRest() {
        val book = device.runInTheService()
        val process = app.pid()
        app.shell("input keyevent HOME")

        device.awaitNoForeground()
        Thread.sleep(GRACE_MILLIS + DownloadsDevice.SETTLE_MILLIS)
        assertEquals("the system ended the app", process, app.pid())
        device.awaitRunning(finished = 0, planned = 6)
        device.api.release()

        device.awaitFinished(chapters = 2)
        device.awaitImages(book, 6)
    }

    private companion object {
        const val LIMIT = "activity_manager data_sync_fgs_timeout_duration"
        const val GRACE = "activity_manager data_sync_fgs_crash_extra_wait_duration"
        const val LIMIT_MILLIS = 6_000L
        const val GRACE_MILLIS = 3_000L
    }
}
