package com.gatuno.devicetests

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** The permission and the Cancel action of the downloads notification on a device (#762, `DOWN-C10`, `DOWN-C11`). */
@RunWith(AndroidJUnit4::class)
class DownloadsNotificationTest {
    @get:Rule
    internal val device = DownloadsDevice()
    private val app get() = device.app
    private val api get() = device.api

    @Before
    fun hold() = api.hold()

    @Test
    fun thePermissionIsAskedOnceAndADenialChangesNothingButTheNotification() {
        val books = List(2) { api.addBook(chapterCount = 1, pages = 3) }
        app.open()
        device.await(APP) { app.packageInFront() }

        device.queue(books[0])
        device.await(true) { app.clickId("com.android.permissioncontroller:id/permission_deny_button") }
        device.await(APP) { app.packageInFront() }
        device.awaitAnyForeground()
        // Another start of the Activity and another chapter: neither asks again.
        app.shell("input keyevent HOME")
        app.open()
        device.queue(books[1])
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        assertEquals(APP, app.packageInFront())
        api.release()

        books.forEach { device.awaitImages(it, 3) }
        device.awaitNoForeground()
        assertEquals(emptyList<Shown>(), app.notifications())
    }

    @Test
    fun cancelPausesTheActiveChaptersAndEndsTheService() {
        app.allowNotifications()
        val book = device.runInTheService()
        device.awaitRunning(finished = 0, planned = 6)
        app.closeTask()

        pressCancel()

        device.awaitNoForeground()
        assertStaysPaused(book)
    }

    @Test
    fun cancelOnANotificationWhoseProcessDiedPausesTheChaptersToo() {
        val book = api.addBook(chapterCount = 2, pages = 3)
        app.allowNotifications()
        device.queue(book)
        device.awaitRunning(finished = 0, planned = 6)
        device.awaitImages(book, 2)
        app.killProcess()
        device.await(null) { app.pid() }

        pressCancel()

        assertStaysPaused(book)
    }

    @Test
    fun theResultCountsTheChaptersOfTheRunAndACancelledRunLeavesNone() {
        app.allowNotifications()
        val (first, second, third) = listOf(2, 1, 1).map { api.addBook(chapterCount = it, pages = 3) }
        device.queue(first)
        device.awaitRunning(finished = 0, planned = 6)
        api.release()
        device.awaitFinished(chapters = 2)

        // Another run, on a device that has 2 chapters: it tells its own one.
        device.queue(second)
        device.awaitFinished(chapters = 1)
        app.probe("clearNotifications" to "now")
        device.await(emptyList()) { app.notifications() }

        api.hold()
        device.queue(third)
        device.awaitRunning(finished = 0, planned = 3)
        device.awaitImages(third, 1)
        pressCancel()

        assertStaysPaused(third)
    }

    private fun pressCancel() {
        app.shell("cmd statusbar expand-notifications")
        device.await(true) { app.click(app.string("app_downloads_notification_cancel")) }
    }

    /** The notification is gone, and the held images are answered with none asked for after them. */
    private fun assertStaysPaused(book: String) {
        device.await(emptyList()) { app.notifications() }
        val asked = api.imagesAskedOf(book)
        api.release()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        assertEquals(asked, api.imagesAskedOf(book))
        assertEquals(emptyList<Shown>(), app.notifications())
    }
}
