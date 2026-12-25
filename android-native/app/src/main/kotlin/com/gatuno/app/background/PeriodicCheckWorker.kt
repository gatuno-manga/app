package com.gatuno.app.background

import android.content.Context
import androidx.work.WorkerParameters
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.CheckEnd
import com.gatuno.core.ffi.Core
import kotlinx.coroutines.CancellationException

/**
 * The periodic check for new chapters (`DOWN-C17`). It holds no logic: the Work input carries no
 * ids, and Rust decides what to do ([com.gatuno.core.ffi.Downloads.checkNewChapters]): it reads
 * the books that have automatic download on, queues what is new, and does nothing when signed out,
 * with no server, or while the server cannot be reached. The chapters it queues are run by the
 * queue Worker, which the watcher of "queue has work" enqueues.
 *
 * A stopped Worker (cancelled, or at the end of its time) tells Rust to stop the check, which
 * would otherwise run on past it; the downloads in progress are left alone.
 */
internal class PeriodicCheckWorker(
    context: Context,
    parameters: WorkerParameters,
    start: CoreStart,
) : CoreWorker(context, parameters, start) {
    // WorkManager builds a Worker with exactly these two arguments.
    constructor(context: Context, parameters: WorkerParameters) :
        this(context, parameters, ProcessCoreStart(context))

    override suspend fun doWork(core: Core): Result {
        val downloads = core.downloads()
        return try {
            resultOf(downloads.checkNewChapters())
        } catch (cancelled: CancellationException) {
            downloads.stopCheck()
            throw cancelled
        }
    }

    /** Every [CheckEnd] is mapped on purpose: only a failed check is tried again before the next period. */
    private fun resultOf(end: CheckEnd): Result =
        when (end) {
            CheckEnd.FAILED -> Result.retry()
            CheckEnd.DONE,
            CheckEnd.SKIPPED,
            CheckEnd.SIGNED_OUT,
            CheckEnd.NO_SERVER,
            // Not counted as tried: the check of the next period, or the one on reconnect, runs it.
            CheckEnd.OFFLINE,
            CheckEnd.SESSION_CHANGED,
            CheckEnd.STOPPED,
            -> Result.success()
        }
}
