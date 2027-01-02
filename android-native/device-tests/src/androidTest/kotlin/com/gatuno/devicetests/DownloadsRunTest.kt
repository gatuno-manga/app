package com.gatuno.devicetests

import android.content.pm.ServiceInfo
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import java.util.Base64

/**
 * What runs the download queue on a device (#762, `DOWN-C10`): the Worker with the app closed,
 * the foreground service from a visible Activity, and what follows when the system says no.
 */
@RunWith(AndroidJUnit4::class)
class DownloadsRunTest {
    @get:Rule
    internal val device = DownloadsDevice()
    private val app get() = device.app
    private val api get() = device.api

    @Before
    fun setUp() {
        app.allowNotifications()
        api.hold()
    }

    @Test
    fun theInstalledManifestTypesBothServicesDataSync() {
        for (service in listOf(DOWNLOADS_SERVICE, WORKER_SERVICE)) {
            assertEquals(service, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC, app.declaredType(service))
        }
    }

    @Test
    fun withTheAppClosedTheWorkerRunsTheQueueAndItsNotificationGoesWithIt() {
        val book = api.addBook(chapterCount = 2, pages = 3)
        device.queue(book)
        device.awaitRunning(finished = 0, planned = 6)
        // The system refuses a Worker a foreground service when it starts from the background.
        assertEquals(emptyList<InForeground>(), app.servicesInForeground())

        api.release()

        device.awaitFinished(chapters = 2)
        device.awaitImages(book, 6)
    }

    @Test
    fun aWorkerThatStartsWhileTheAppIsVisibleGetsItsForegroundServiceAndKeepsIt() {
        // Without the service of the Activity, the Worker is the one that runs the queue.
        app.disable(DOWNLOADS_SERVICE)
        val book = api.addBook(chapterCount = 2, pages = 3)
        app.open()
        device.queue(book)
        device.awaitForeground(WORKER_SERVICE)
        device.awaitRunning(finished = 0, planned = 6)

        app.closeTask()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        device.awaitForeground(WORKER_SERVICE)
        api.release()

        device.awaitFinished(chapters = 2)
        device.awaitImages(book, 6)
        device.awaitNoForeground()
    }

    @Test
    fun aVisibleActivityStartsTheServiceWhichRunsOnAfterTheAppIsClosed() {
        val book = device.runInTheService()
        device.awaitRunning(finished = 0, planned = 6)

        app.closeTask()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        device.awaitForeground(DOWNLOADS_SERVICE)
        api.release()

        device.awaitFinished(chapters = 2)
        device.awaitImages(book, 6)
        device.awaitNoForeground()
    }

    @Test
    fun comingBackToTheAppLeavesTheLiveRunAlone() {
        val first = device.runInTheService()
        app.shell("input keyevent HOME")
        app.open()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        device.awaitForeground(DOWNLOADS_SERVICE)

        val second = api.addBook(chapterCount = 1, pages = 3)
        device.queue(second)
        api.release()

        device.awaitFinished(chapters = 3)
        device.awaitImages(first, 6)
        device.awaitImages(second, 3)
        device.awaitNoForeground()
    }

    @Test
    fun openingTheAppLeavesTheNotificationOfTheWorkerThatRunsTheQueue() {
        val book = api.addBook(chapterCount = 2, pages = 3)
        device.queue(book)
        device.awaitRunning(finished = 0, planned = 6)
        // The run asks for its images, so the service of the Activity will find it live.
        device.awaitImages(book, 2)
        val mark = app.mark()

        app.open()
        // The service shows its first notification, with no counts, over that of the Worker, finds
        // the run live and leaves; the Worker puts its counts back within a second (#1007).
        device.await(true) { app.hasLeftForeground(DOWNLOADS_SERVICE, mark) }
        device.await(listOf(device.running(finished = 0, planned = 6)), REPAIR_SECONDS) { app.notifications() }
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)

        assertEquals(listOf(device.running(finished = 0, planned = 6)), app.notifications())
        api.release()
        device.awaitFinished(chapters = 2)
    }

    @Test
    fun theServiceHandsTheQueueOfTheNextUserToTheWorker() {
        app.probe("signIn" to accessTokenOf('1'))
        val first = device.runInTheService()
        val second = api.addBook(chapterCount = 1, pages = 3)

        app.probe("signOut" to "now", "signIn" to accessTokenOf('2'), "download" to second)

        device.awaitImages(second, 1)
        api.release()
        device.awaitFinished(chapters = 1)
        device.awaitImages(second, 3)
        assertEquals("the queue of the user who left ran on", 2, api.imagesAskedOf(first).size)
    }

    @Test
    fun aServiceStartTheSystemRefusesEnqueuesTheWorker() {
        // Nothing is queued, so only the refused start can enqueue the Worker.
        val mark = app.mark()

        app.probe("startService" to "now")

        device.await(true) { "startForegroundService() not allowed" in app.systemLogSince(mark) }
        device.await(true) { "Starting work for com.gatuno.app.background.DownloadsWorker" in app.systemLogSince(mark) }
    }

    @Test
    fun aRunGoesOnForTheNextUserAfterASignOutAndASignIn() {
        val (first, second) = List(2) { api.addBook(chapterCount = 1, pages = 3) }
        app.probe("signIn" to accessTokenOf('1'), "download" to first)
        device.awaitImages(first, 1)

        app.probe("signOut" to "now", "signIn" to accessTokenOf('2'), "download" to second)
        device.awaitImages(second, 1)
        api.release()

        device.awaitFinished(chapters = 1)
        device.awaitImages(second, 3)
        assertEquals("the queue of the user who left ran on", 1, api.imagesAskedOf(first).size)
    }

    @Test
    fun manySmallFilesStayUnderTheNotificationRateOfTheSystem() {
        val book = api.addBook(chapterCount = 3, pages = 100)
        app.open()
        device.queue(book)
        device.awaitRunning(finished = 0, planned = 300)
        // The Worker and the service both show the notification as they start; the rate asked
        // about is the one of the files.
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        val mark = app.mark()

        api.release()

        device.awaitImages(book, 300)
        device.awaitFinished(chapters = 3)
        assertFalse("Shedding 0|$APP" in app.systemLogSince(mark))
    }

    /** An access token of the user whose id is made of [digit]; the app does not check signatures. */
    private fun accessTokenOf(digit: Char): String {
        fun part(json: String) = Base64.getUrlEncoder().withoutPadding().encodeToString(json.toByteArray())
        val user = "00000000-0000-4000-8000-000000000000".dropLast(1) + digit
        return part("""{"alg":"none"}""") + "." + part("""{"sub":"$user","roles":["user"],"exp":4000000000}""") + ".sig"
    }

    private companion object {
        /** For a summary that is told again every second. */
        const val REPAIR_SECONDS = 5L
    }
}
