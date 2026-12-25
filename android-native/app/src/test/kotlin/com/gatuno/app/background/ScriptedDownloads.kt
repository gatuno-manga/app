package com.gatuno.app.background

import com.gatuno.core.ffi.CheckEnd
import com.gatuno.core.ffi.PeriodicCheck
import com.gatuno.core.ffi.PeriodicCheckListener
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueOutcome
import com.gatuno.core.ffi.QueueRun
import com.gatuno.core.ffi.QueueRunner
import com.gatuno.core.ffi.QueueSummary
import com.gatuno.core.ffi.QueueSummaryListener
import com.gatuno.core.ffi.QueueWorkListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ffi.Work
import com.gatuno.testing.fakes.FakeDownloads
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.CompletableDeferred

/** A summary with [active] chapters running, [failed] failed and [done] done, and no file counted. */
internal fun summary(
    active: UInt = 0u,
    failed: UInt = 0u,
    done: UInt = 0u,
) = QueueSummary(
    queued = 0u,
    held = 0u,
    running = active,
    paused = 0u,
    failed = failed,
    done = done,
    filesFinished = 0u,
    filesPlanned = 0u,
)

/** [this] with [count] chapters more, all held. */
internal fun QueueSummary.withHeld(count: UInt) = copy(queued = queued + count, held = held + count)

/** A [com.gatuno.core.ffi.Downloads] that a test drives: the run waits for [finish], and the watches are scripted. */
internal class ScriptedDownloads(
    var summaryNow: QueueSummary = summary(),
    var workNow: Work = Work.IDLE,
) : FakeDownloads() {
    private val ending = CompletableDeferred<QueueRun>()
    val calls = mutableListOf<String>()

    /** Called after each run ended, with the work the queue asks for then left in [workNow]. */
    var afterRun: (ScriptedDownloads) -> Unit = {}
    val workListeners = mutableListOf<QueueWorkListener>()

    /** Makes the work watch end before it emits, as Rust does when it closes the stream. */
    var closesWorkBeforeEmitting = false
    val periodicListeners = mutableListOf<PeriodicCheckListener>()
    private val checking = CompletableDeferred<CheckEnd>()

    /** Ends the run with [end] and [outcome]. */
    fun finish(
        end: QueueEnd,
        outcome: QueueOutcome = QueueOutcome.Empty,
    ) {
        ending.complete(QueueRun(end, outcome))
    }

    /** Ends the check for new chapters with [end]. */
    fun finishCheck(end: CheckEnd) {
        checking.complete(end)
    }

    override suspend fun checkNewChapters(): CheckEnd {
        calls += "checkNewChapters"
        return checking.await()
    }

    override fun stopCheck() {
        calls += "stopCheck"
    }

    override fun subscribePeriodicCheck(listener: PeriodicCheckListener): Subscription {
        periodicListeners += listener
        listener.value(PeriodicCheck.NOT_NEEDED)
        return FakeSubscription()
    }

    /** Whether a run that is not of this Worker is live. */
    var runnerNow = QueueRunner.FREE

    override fun queueRunner(): QueueRunner = runnerNow

    override suspend fun runQueue(): QueueRun {
        calls += "runQueue"
        return ending.await().also { afterRun(this) }
    }

    override fun stop() {
        calls += "stop"
    }

    override suspend fun stopAndWait() {
        calls += "stopAndWait"
    }

    override suspend fun pauseAll() {
        calls += "pauseAll"
    }

    override fun subscribeQueueSummary(listener: QueueSummaryListener): Subscription {
        listener.value(summaryNow)
        return FakeSubscription()
    }

    override fun subscribeQueueWork(listener: QueueWorkListener): Subscription {
        workListeners += listener
        if (closesWorkBeforeEmitting) listener.closed() else listener.value(workNow)
        return FakeSubscription()
    }
}
