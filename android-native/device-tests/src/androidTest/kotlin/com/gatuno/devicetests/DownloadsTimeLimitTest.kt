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
 *
 * The values are set as local overrides, which a sync of the device's flags does not write over. Google
 * Play services syncs them at times of its own, and one during the test put the limit of six hours
 * back under a service whose six seconds were running: it was never stopped (#1017).
 */
@RunWith(AndroidJUnit4::class)
class DownloadsTimeLimitTest {
    @get:Rule
    internal val device = DownloadsDevice()
    private val app get() = device.app

    @Before
    fun shortenTheLimit() {
        // An override tells nobody of itself: the system reads it at the next change of the value.
        for ((name, millis) in listOf(LIMIT to LIMIT_MILLIS, GRACE to GRACE_MILLIS)) {
            app.shell("device_config override $name $millis")
            app.shell("device_config put $name $millis")
        }
        // The system takes the values over on a thread of its own, and a service that starts before
        // that keeps the limit of six hours (#852).
        device.await(true) {
            val used = app.shell("dumpsys activity settings")
            LIMITS.all { (name, millis) -> "$name=$millis\n" in used }
        }
        app.allowNotifications()
        device.api.hold()
    }

    @After
    fun restoreTheLimit() {
        // The delete is what has the system go back to its own value, and one of a value a sync took
        // away tells it of nothing: so there is a value to delete.
        for (name in listOf(LIMIT, GRACE)) {
            app.shell("device_config clear_override $name")
            app.shell("device_config put $name $LIMIT_MILLIS")
            app.shell("device_config delete $name")
        }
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
        const val GRACE = "activity_manager fgs_crash_extra_wait_duration"
        const val LIMIT_MILLIS = 6_000L
        const val GRACE_MILLIS = 3_000L
        val LIMITS =
            listOf(LIMIT to LIMIT_MILLIS, GRACE to GRACE_MILLIS).map { (key, millis) ->
                key.substringAfter(' ') to
                    millis
            }
    }
}
