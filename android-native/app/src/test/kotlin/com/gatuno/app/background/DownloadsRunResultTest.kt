package com.gatuno.app.background

import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueSummary
import com.gatuno.core.ffi.QueueSummaryListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.testing.fakes.FakeDownloads
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** When the summaries of a run reach the notification (#762). */
class DownloadsRunResultTest {
    /** Tells each summary the test gives to whoever subscribed. */
    private class Telling : FakeDownloads() {
        val ending = CompletableDeferred<QueueEnd>()
        val listeners = mutableListOf<QueueSummaryListener>()
        private var now = summary(active = 1u)

        fun tell(next: QueueSummary) {
            now = next
            listeners.forEach { it.value(next) }
        }

        override suspend fun runQueue() = ending.await()

        override fun stop() = Unit

        override fun subscribeQueueSummary(listener: QueueSummaryListener): Subscription {
            listeners += listener
            listener.value(now)
            return FakeSubscription()
        }
    }

    private val downloads = Telling()
    private val shown = mutableListOf<UInt>()

    @Test
    fun many_changes_at_once_are_told_as_the_first_and_the_newest() =
        runTest {
            val run = async { downloads.runWithSummaries { shown += it.running } }
            runCurrent()
            for (active in 2u..50u) {
                downloads.tell(summary(active = active))
                runCurrent()
            }
            advanceTimeBy(1_000)

            assertEquals(listOf(1u, 50u), shown.distinct())
            run.cancel()
        }

    @Test
    fun a_summary_with_none_after_it_is_told_again_every_second() =
        runTest {
            val run = async { downloads.runWithSummaries { shown += it.running } }
            advanceTimeBy(3_500)

            assertEquals(List(4) { 1u }, shown)
            run.cancel()
        }

    @Test
    fun the_answer_has_the_summary_of_the_end_although_the_watch_was_not_told_it_yet() =
        runTest {
            val run = async { downloads.runWithSummaries { shown += it.running } }
            runCurrent()
            downloads.tell(summary(done = 2u))
            downloads.ending.complete(QueueEnd.DRAINED)

            assertEquals(summary(done = 2u), run.await().last)
        }

    @Test
    fun a_run_that_finished_or_failed_no_chapter_has_nothing_to_tell() {
        val before = summary(active = 1u, done = 2u)

        assertNull(DownloadsRunResult(QueueEnd.DRAINED, before, summary(done = 2u)).toTell())
        assertNull(DownloadsRunResult(QueueEnd.STOPPED, before, summary(done = 3u)).toTell())
        assertEquals(
            DownloadsText.Finished(3),
            DownloadsRunResult(QueueEnd.DRAINED, before, summary(done = 3u)).toTell(),
        )
    }
}
