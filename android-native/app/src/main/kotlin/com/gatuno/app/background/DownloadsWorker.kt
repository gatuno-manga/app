package com.gatuno.app.background

import android.content.Context
import androidx.work.ForegroundInfo
import androidx.work.WorkerParameters
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.QueueEnd

/**
 * Runs the download queue with the app closed (`DOWN-C10`). It holds no logic: the Work input
 * carries no ids, and Rust decides what runs ([com.gatuno.core.ffi.Downloads.runQueue]). It
 * shows the one notification through WorkManager's foreground service, typed `dataSync` in the
 * manifest, and ends when Rust says the queue is drained or stopped.
 *
 * A stopped Worker (cancelled, timed out) asks Rust to stop the run, so no transfer outlives it.
 * After a sign-out or a server change Rust answers [QueueEnd.STOPPED] or
 * [QueueEnd.SESSION_CHANGED]: the Worker succeeds and nothing restarts the run.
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
        val result =
            core.downloads().runWithSummaries { summary ->
                if (summary.isActive()) notices.update(summary.text())
            }
        result.last?.takeIf { result.end == QueueEnd.DRAINED && it.hasResult() }?.let { notices.post(it.text()) }
        return Result.success()
    }

    private fun foregroundInfoOf(text: DownloadsText): ForegroundInfo {
        val notice = notices.ongoing(text)
        return ForegroundInfo(notice.id, notice.notification, notice.type)
    }
}
