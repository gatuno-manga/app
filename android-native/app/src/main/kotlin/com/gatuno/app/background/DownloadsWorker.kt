package com.gatuno.app.background

import android.content.Context
import androidx.work.ForegroundInfo
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueRunner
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
 * (#761), so a run that the session changed under is followed by one for whoever is there now.
 *
 * It is enqueued as expedited work ([enqueueDownloads]), so that the system starts it soon. It
 * gets a foreground service only when the app is allowed one at that moment, as it is while the
 * Activity is visible: from the background the system refuses it, expedited or not, and the run
 * is then an ordinary Worker, with its notification and the time limit of a job. WorkManager runs
 * a Worker that reached the limit again.
 *
 * The same Worker is the short run of a queue whose chapters are all held ([applyDownloadsSchedule]).
 * Its tag says what for, and when the queue still waits for that after the run it leaves another work
 * that waits longer ([waitAgain]): nothing tells the system that a server is back (#852).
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

    /** The name of the work of held chapters this is, or null when it is not one. */
    private val heldName: String? = listOf(HELD_WORK_NAME, HELD_UNMETERED_WORK_NAME).firstOrNull { it in tags }

    /** What the chapters wait for whose work this is, or null when it is not the work of held ones. */
    private val waitsFor: Work? =
        when (heldName) {
            HELD_WORK_NAME -> Work.HELD_BY_CONNECTION
            HELD_UNMETERED_WORK_NAME -> Work.HELD_BY_NETWORK
            else -> null
        }

    override suspend fun getForegroundInfo(): ForegroundInfo = foregroundInfoOf(DownloadsText.Starting)

    /** As a retry, with a work that has an id of its own; see [waitAgain]. */
    override suspend fun onInitFailed(): Result = comesBack(heldName ?: QUEUE_AGAIN_WORK_NAME, ComesBack.TRIED)

    override suspend fun doWork(core: Core): Result {
        // Another run is live: the notification is its own, and this Worker does not touch it.
        if (core.downloads().queueRunner() == QueueRunner.LIVE) return after(core, QueueEnd.BUSY)
        // The system refuses a foreground start from the background; the work then runs as an
        // ordinary Worker, within its own time limit, and the next one resumes the queue.
        // A Worker appended to one that ran the whole queue finds it idle and shows nothing, and
        // so does one whose chapters are all held: it may start none (#852).
        if (core.downloads().queueWork().firstOrNull() == Work.PENDING) {
            try {
                setForeground(foregroundInfoOf(DownloadsText.Starting))
            } catch (_: IllegalStateException) {
                // Not allowed from the background right now.
            }
        }
        return runUntilQuiet(core)
    }

    /**
     * Runs the queue, and again while Rust says it has work after a drained run (#764): a chapter
     * that became ready as this run was returning is picked up by reading the value once more. A
     * queue that keeps refilling is handed over to a later work after [MAX_RERUNS] reruns, so one
     * Worker never holds the run forever.
     *
     * The same goes for a run the session changed under: the queue of the new user is run here, at
     * once, and does not wait for a later work (#762).
     */
    private suspend fun runUntilQuiet(core: Core): Result {
        var end = runOnce(core)
        var reruns = 0
        var pending = pendingAfter(core, end)
        while (pending == true && reruns++ < MAX_RERUNS) {
            end = runOnce(core)
            pending = pendingAfter(core, end)
        }
        // Still pending after the reruns, or a flow Rust closed before it emitted.
        return if (pending != false) comesBack(QUEUE_AGAIN_WORK_NAME, ComesBack.TRIED) else after(core, end)
    }

    /** What follows a run that left nothing to run now: the work of held chapters may have to come back. */
    private suspend fun after(
        core: Core,
        end: QueueEnd,
    ): Result =
        when {
            heldName == null -> resultOf(end)
            end == QueueEnd.BUSY -> comesBack(heldName, ComesBack.BUSY)
            // They still wait for the cause of this work. When it is another one the shell has enqueued
            // the work for that, and when nothing is left it cancels this one.
            core.downloads().queueWork().firstOrNull() == waitsFor -> comesBack(heldName, ComesBack.TRIED)
            else -> resultOf(end)
        }

    /** Leaves a later work under [name], and ends this one. */
    private suspend fun comesBack(
        name: String,
        reason: ComesBack,
    ): Result {
        WorkManager.getInstance(applicationContext).waitAgain(name, tags, reason)
        return Result.success()
    }

    /** Whether Rust has work after a run that ended with [end]; `null` when it closed the flow without saying. */
    private suspend fun pendingAfter(
        core: Core,
        end: QueueEnd,
    ): Boolean? =
        if (end != QueueEnd.DRAINED && end != QueueEnd.SESSION_CHANGED) {
            false
        } else {
            core
                .downloads()
                .queueWork()
                .firstOrNull()
                ?.let { it == Work.PENDING }
        }

    /**
     * One run. The system refuses the foreground start of a Worker that begins with the app in the
     * background, so the notification is then an ordinary one and nothing but this removes it
     * (#762). A run that found another live leaves it: it is the notification of that other run.
     */
    private suspend fun runOnce(core: Core): QueueEnd {
        var end: QueueEnd? = null
        val result =
            try {
                core
                    .downloads()
                    .runWithSummaries { summary -> if (summary.isActive()) notices.update(summary.text()) }
                    .also { end = it.end }
            } finally {
                if (end != QueueEnd.BUSY) notices.clearOngoing()
            }
        result.outcome.text()?.let(notices::post)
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
            // The user of the session changed, and whoever is there now has nothing to run.
            QueueEnd.SESSION_CHANGED -> Result.success()
        }

    private fun foregroundInfoOf(text: DownloadsText): ForegroundInfo {
        val notice = notices.ongoing(text)
        return ForegroundInfo(notice.id, notice.notification, notice.type)
    }

    private companion object {
        /** Runs after the first one in the same Worker; a later work goes on beyond them. */
        const val MAX_RERUNS = 3
    }
}
