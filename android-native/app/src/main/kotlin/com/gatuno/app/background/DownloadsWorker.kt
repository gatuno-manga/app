package com.gatuno.app.background

import android.content.Context
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.Work
import kotlinx.coroutines.flow.firstOrNull

/**
 * Runs the download queue with the app closed (`DOWN-C10`). It holds no logic: the Work input
 * carries no ids, and Rust decides what runs ([com.gatuno.core.ffi.Downloads.runQueue]). It
 * shows the one notification through WorkManager's foreground service, typed `dataSync` in the
 * manifest, and ends when Rust says the queue is drained or stopped.
 *
 * A stopped Worker (cancelled, timed out) asks Rust to stop the run, so no transfer outlives it.
 * Every [QueueEnd] is mapped on purpose, in [resultOf]: a queue is of the user of the session
 * (#761), so a run that the session changed under is run again for whoever is there now.
 *
 * It is enqueued as expedited work ([enqueueDownloads]), so that the system lets it start its
 * foreground notification from the background. A system that has no expedited quota left runs it
 * as ordinary work, which may refuse the foreground start and then stops at the limit of 10
 * minutes: the unique work is enqueued again when the queue has work and no run is live.
 */
internal class DownloadsWorker(
    context: Context,
    parameters: WorkerParameters,
    start: CoreStart,
) : CoreWorker(context, parameters, start) {
    // WorkManager builds a Worker with exactly these two arguments.
    constructor(context: Context, parameters: WorkerParameters) :
        this(context, parameters, ProcessCoreStart(context))

    private val notices = DownloadsNotices(context)

    override suspend fun getForegroundInfo(): ForegroundInfo = foregroundInfoOf(DownloadsText.Starting)

    override suspend fun doWork(core: Core): Result {
        // The system may refuse a foreground start from the background; the work then runs
        // as an ordinary Worker, within its own time limit, and the next one resumes the queue.
        try {
            setForeground(foregroundInfoOf(DownloadsText.Starting))
        } catch (_: IllegalStateException) {
            // Not allowed from the background right now.
        }
        return runUntilQuiet(core)
    }

    /**
     * Runs the queue, and again while Rust says it has work after a drained run (#764): the unique
     * work is enqueued with KEEP, so a chapter that became ready as this run was returning found
     * the work still there and enqueued nothing, and the edge was spent. Reading the value once
     * the run ended is what picks that chapter up. A queue that keeps refilling is handed back to
     * WorkManager after [MAX_RERUNS] reruns, so one Worker never holds the run forever.
     */
    private suspend fun runUntilQuiet(core: Core): Result {
        var end = runOnce(core)
        var reruns = 0
        var pending = pendingAfter(core, end)
        while (pending == true && reruns++ < MAX_RERUNS) {
            end = runOnce(core)
            pending = pendingAfter(core, end)
        }
        // Still pending after the reruns, or a flow Rust closed before it emitted: hand it back.
        return if (pending != false) Result.retry() else resultOf(end)
    }

    /** Whether Rust has work after a run that ended with [end]; `null` when it closed the flow without saying. */
    private suspend fun pendingAfter(
        core: Core,
        end: QueueEnd,
    ): Boolean? =
        if (end != QueueEnd.DRAINED) {
            false
        } else {
            core
                .downloads()
                .queueWork()
                .firstOrNull()
                ?.let { it == Work.PENDING }
        }

    private suspend fun runOnce(core: Core): QueueEnd {
        val result =
            core.downloads().runWithSummaries { summary ->
                if (summary.isActive()) notices.update(summary.text())
            }
        result.last?.takeIf { result.end == QueueEnd.DRAINED && it.hasResult() }?.let { notices.post(it.text()) }
        return result.end
    }

    private fun resultOf(end: QueueEnd): Result =
        when (end) {
            // Nothing is left to run.
            QueueEnd.DRAINED -> Result.success()
            // Rust was asked to stop (this Worker cancelled, a sign-out, a server change): the one
            // who asked decides whether another run follows.
            QueueEnd.STOPPED -> Result.success()
            // The foreground service holds the live run and feeds the notification; this Worker
            // has nothing to do, and the watcher enqueues again when the queue has work.
            QueueEnd.BUSY -> Result.success()
            // The user of the session changed: another queue may be waiting, so run again.
            QueueEnd.SESSION_CHANGED -> Result.retry()
        }

    private fun foregroundInfoOf(text: DownloadsText): ForegroundInfo {
        val notice = notices.ongoing(text)
        return ForegroundInfo(notice.id, notice.notification, notice.type)
    }

    private companion object {
        /** Runs after the first one in the same Worker; the work is retried beyond them. */
        const val MAX_RERUNS = 3
    }
}
