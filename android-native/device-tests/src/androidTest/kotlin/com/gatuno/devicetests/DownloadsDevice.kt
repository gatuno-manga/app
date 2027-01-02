package com.gatuno.devicetests

import android.content.pm.ServiceInfo
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertEquals
import org.junit.rules.ExternalResource

/**
 * An app set up with a server of its own for each test, and the waits the tests share. Every test
 * starts on Wi-Fi, which the default rule of the downloads asks for: a device without it fails here,
 * and not later as a queue that never runs (#852).
 */
internal class DownloadsDevice : ExternalResource() {
    val app by lazy { InstalledApp(InstrumentationRegistry.getInstrumentation()) }
    val network by lazy { DeviceNetwork(app) }
    lateinit var api: FakeApi

    override fun before() {
        api = FakeApi()
        network.use(Bearer.WIFI)
        app.clear()
        app.probe("server" to api.url)
    }

    override fun after() {
        app.shell("cmd statusbar collapse")
        app.clear()
        api.close()
        network.use(Bearer.WIFI)
    }

    /** Queues every chapter of [book], with no Activity unless one is open. */
    fun queue(book: String) = app.probe("download" to book)

    /**
     * Waits until [read] gives [expected]; the failure shows the last value, the windows on screen,
     * and the jobs and the works of the app. The last is long, and the report cuts the end off.
     */
    fun <T> await(
        expected: T,
        seconds: Long = WAIT_SECONDS,
        read: () -> T,
    ) {
        val end = System.nanoTime() + seconds * NANOS
        var last = read()
        while (last != expected && System.nanoTime() < end) {
            Thread.sleep(POLL_MILLIS)
            last = read()
        }
        if (last != expected) {
            val screen = "Windows on screen, front first: ${app.windowsOnScreen()}"
            val waited = "after waiting $seconds s for $expected, still $last. $screen"
            assertEquals("$waited\n${app.worksNow()}\n", expected, last)
        }
    }

    /**
     * [await] for what a work of the closed app does. The system may leave a work that is due waiting
     * for others for up to half an hour, so while the app has no process each look asks it to run the
     * works whose constraints and delay are all met, and no other.
     */
    fun <T> awaitWork(
        expected: T,
        seconds: Long = WAIT_SECONDS,
        read: () -> T,
    ) = await(expected, seconds) {
        if (app.pid() == null) app.runDueWorks()
        read()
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
    fun awaitFinished(
        chapters: Int,
        seconds: Long = WAIT_SECONDS,
    ) = await(finished(chapters), seconds) { app.notifications() }

    /** [awaitFinished] for a run that a work of the closed app starts; see [awaitWork]. */
    fun awaitFinishedByWork(
        chapters: Int,
        seconds: Long = WAIT_SECONDS,
    ) = awaitWork(finished(chapters), seconds) { app.notifications() }

    private fun finished(chapters: Int): List<Shown> {
        val title = app.string("app_downloads_notification_complete_title")
        val text = app.string("app_downloads_notification_complete_body", chapters)
        return listOf(Shown(title, text))
    }

    /** Waits until [service] alone is in the foreground, typed `dataSync`. */
    fun awaitForeground(service: String) =
        await(
            listOf(InForeground(service, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC)),
        ) { app.servicesInForeground() }

    /**
     * Opens the app and queues a new book that the service of the Activity runs, and returns it.
     * The queue starts the Worker and the service together and either may get the run, so the
     * Worker is held back until the service has it.
     */
    fun runInTheService(): String {
        app.probe("worker" to "hold")
        val book = api.addBook(chapterCount = 2, pages = 3)
        app.open()
        queue(book)
        awaitForeground(DOWNLOADS_SERVICE)
        awaitImages(book, 2)
        app.probe("worker" to "free")
        return book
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

        /** For work that waits for the first retry of WorkManager, whose alarm may be 22 s late. */
        const val RETRY_SECONDS = 90L
        private const val NANOS = 1_000_000_000L
        private const val POLL_MILLIS = 250L

        /** For what must not happen: long enough for it to have happened. */
        const val SETTLE_MILLIS = 3_000L
    }
}
