package com.gatuno.devicetests

import android.content.pm.ServiceInfo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.rules.ExternalResource

/** An app set up with a server of its own for each test, and the waits the tests share. */
internal class DownloadsDevice : ExternalResource() {
    val app by lazy { InstalledApp(InstrumentationRegistry.getInstrumentation()) }
    lateinit var api: FakeApi

    override fun before() {
        api = FakeApi()
        app.clear()
        app.probe("server" to api.url)
    }

    override fun after() {
        app.shell("cmd statusbar collapse")
        app.clear()
        api.close()
    }

    /** Queues every chapter of [book], with no Activity unless one is open. */
    fun queue(book: String) = app.probe("download" to book)

    /** Waits until [read] gives [expected]; the failure shows the last value. */
    fun <T> await(
        expected: T,
        read: () -> T,
    ) {
        val end = System.nanoTime() + WAIT_NANOS
        var last = read()
        while (last != expected && System.nanoTime() < end) {
            Thread.sleep(POLL_MILLIS)
            last = read()
        }
        assertEquals("after waiting $WAIT_SECONDS s", expected, last)
    }

    fun awaitRunning(
        finished: Int,
        planned: Int,
    ) = await(listOf(running(finished, planned))) { app.notifications() }

    fun running(
        finished: Int,
        planned: Int,
    ) = Shown(
        app.string("app_downloads_notification_running_title"),
        app.string("app_downloads_notification_running_body", finished, planned),
    )

    /** Waits for the one notification left to say that [chapters] chapters are downloaded. */
    fun awaitFinished(chapters: Int) {
        val title = app.string("app_downloads_notification_complete_title")
        val text = app.string("app_downloads_notification_complete_body", chapters)
        await(listOf(Shown(title, text))) { app.notifications() }
    }

    /** Waits until [service] alone is in the foreground, typed `dataSync`. */
    fun awaitForeground(service: String) =
        await(
            listOf(InForeground(service, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)),
        ) { app.servicesInForeground() }

    /**
     * Opens the app and queues a new book until the service of the Activity is the one that got the
     * run, and returns that book. The queue starts the Worker and the service together, whichever
     * is first runs it, and either may be first.
     */
    fun runInTheService(): String {
        repeat(ATTEMPTS) {
            val book = api.addBook(chapterCount = 2, pages = 3)
            app.open()
            queue(book)
            awaitImages(book, 2)
            // The one that found the other running shows up for a moment, also after the run began.
            Thread.sleep(LOSER_MILLIS)
            if (app.servicesInForeground().singleOrNull()?.service == DOWNLOADS_SERVICE) return book
            restart()
        }
        throw AssertionError("the service never got the run in $ATTEMPTS attempts")
    }

    /** The app as [before] leaves it; the permission to notify stays granted. */
    private fun restart() {
        app.clear()
        app.allowNotifications()
        app.probe("server" to api.url)
    }

    /** Waits until one service of the app is in the foreground, typed `dataSync`: the Worker's or the Activity's. */
    fun awaitAnyForeground() =
        await(listOf(ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)) { app.servicesInForeground().map { it.type } }

    fun awaitNoForeground() = await(emptyList()) { app.servicesInForeground() }

    fun awaitImages(
        book: String,
        count: Int,
    ) = await(count) { api.imagesAskedOf(book).size }

    companion object {
        /** Under the 30 s backoff of WorkManager: work that waits for a retry fails the test. */
        const val WAIT_SECONDS = 25L
        private const val WAIT_NANOS = WAIT_SECONDS * 1_000_000_000L
        private const val ATTEMPTS = 20
        private const val LOSER_MILLIS = 1_500L
        private const val POLL_MILLIS = 250L

        /** For what must not happen: long enough for it to have happened. */
        const val SETTLE_MILLIS = 3_000L
    }
}
