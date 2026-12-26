package com.gatuno.devicetests

import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/**
 * What the downloads notice with no run of the queue live (#852): a server that is back while the
 * network stayed, a network that is back, a rule that was relaxed (`DOWN-O3`, `DOWN-C13`), and a lost
 * file (`DOWN-C21`); with the app open, and closed with no process of it left.
 */
@RunWith(AndroidJUnit4::class)
class DownloadsHeldTest {
    @get:Rule
    internal val device = DownloadsDevice()
    private val app get() = device.app
    private val api get() = device.api

    @Before
    fun setUp() {
        app.allowNotifications()
    }

    /** Queues a book of one chapter and takes the server away in the middle of it. */
    private fun holdByTheServer(): String {
        val book = api.addBook(chapterCount = 1, pages = 3)
        api.hold()
        device.queue(book)
        device.awaitImages(book, 1)
        api.stop()
        awaitNothingRuns()
        return book
    }

    /** The chapters are held: no notification, no service, and it stays so. */
    private fun awaitNothingRuns() {
        device.await(emptyList()) { app.notifications() }
        device.awaitNoForeground()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        assertEquals(emptyList<Shown>(), app.notifications())
    }

    private fun killProcess() {
        app.shell("input keyevent HOME")
        app.killProcess()
        device.await(null) { app.pid() }
    }

    @Test
    fun aServerThatIsBackWhileTheNetworkStayedRunsTheQueueOfTheOpenApp() {
        app.open()
        val book = holdByTheServer()

        api.start()

        // The server is asked every 30 s at most, and twice before it counts as back.
        device.awaitFinished(chapters = 1, seconds = 45)
        device.awaitImages(book, 3)
    }

    @Test
    fun aServerThatIsBackWhileTheNetworkStayedRunsTheQueueWithTheAppClosed() {
        val book = holdByTheServer()
        killProcess()

        api.start()

        device.awaitFinishedByWork(chapters = 1, seconds = DownloadsDevice.RETRY_SECONDS)
        device.awaitImages(book, 3)
    }

    @Test
    fun aNetworkThatIsBackRunsTheQueueWithTheAppClosedAndNothingRunsBefore() {
        val book = holdByTheServerWithNoNetwork()
        api.start()
        Thread.sleep(DownloadsDevice.SETTLE_MILLIS)
        assertEquals("something ran without a network", null, app.pid())

        device.network.use(Bearer.WIFI)

        device.awaitFinishedByWork(chapters = 1)
        device.awaitImages(book, 3)
    }

    private fun holdByTheServerWithNoNetwork(): String {
        val book = api.addBook(chapterCount = 1, pages = 3)
        api.hold()
        device.queue(book)
        device.awaitImages(book, 1)
        // First the network, so that the work of the held chapter has it to wait for.
        device.network.use(Bearer.NONE)
        api.stop()
        awaitNothingRuns()
        killProcess()
        return book
    }

    /**
     * The init fails while a file is where the directory of the store should be. The accessor builds
     * once in a process, so the try that works is one of another process.
     */
    @Test
    fun aWorkerWhoseInitFailsIsRetriedAndRunsTheQueueOnceItPasses() {
        val book = holdByTheServerWithNoNetwork()
        app.runInData("mv $STORE $STORE.away")
        app.runInData("touch $STORE")
        api.start()
        val mark = app.mark()

        device.network.use(Bearer.WIFI)
        device.awaitWork(true) { "Worker result SUCCESS for Work" in app.systemLogSince(mark) }

        app.runInData("rm $STORE")
        app.runInData("mv $STORE.away $STORE")
        killProcess()
        device.awaitFinishedByWork(chapters = 1, seconds = DownloadsDevice.RETRY_SECONDS)
        device.awaitImages(book, 3)
    }

    @Test
    fun relaxingTheRuleRunsTheHeldQueueOfTheOpenApp() {
        app.open()
        relaxTheRuleOfAHeldQueue()
    }

    @Test
    fun relaxingTheRuleRunsTheHeldQueueWithTheAppClosed() = relaxTheRuleOfAHeldQueue()

    private fun relaxTheRuleOfAHeldQueue() {
        device.network.use(Bearer.MOBILE_DATA)
        val book = api.addBook(chapterCount = 1, pages = 3)
        device.queue(book)
        awaitNothingRuns()
        assertEquals("the rule held nothing", emptySet<String>(), api.imagesAskedOf(book))

        app.probe("allowMobileData" to "now")

        device.awaitFinished(chapters = 1)
        device.awaitImages(book, 3)
    }

    @Test
    fun anUnmeteredNetworkRunsTheQueueTheRuleHeldWithTheAppClosed() {
        device.network.use(Bearer.MOBILE_DATA)
        val book = api.addBook(chapterCount = 1, pages = 3)
        device.queue(book)
        awaitNothingRuns()
        killProcess()

        device.network.use(Bearer.WIFI)

        device.awaitFinishedByWork(chapters = 1)
        device.awaitImages(book, 3)
    }

    @Test
    fun aStartWithNothingToRunFindsTheChapterThatLostItsFiles() {
        device.queue(api.addBook(chapterCount = 2, pages = 3))
        device.awaitFinished(chapters = 2)
        assertEquals("done 2 paused 0", app.probe("count" to "now"))
        killProcess()
        val chapters = app.runInData("ls $DOWNLOADS").trim().lines()
        assertEquals(2, chapters.size)
        app.runInData("rm -r $DOWNLOADS/${chapters.first()}")

        app.open()

        device.await("done 1 paused 1") { app.probe("count" to "now") }
    }

    @Test
    fun redCheckOfTheHeldPart() = assertEquals("red check of the held part", 1, 2)

    private companion object {
        const val STORE = "no_backup/gatuno/store"
        const val DOWNLOADS = "no_backup/gatuno/downloads"
    }
}
