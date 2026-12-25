package com.gatuno.app.background

import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueSummary
import com.gatuno.core.ffi.Work
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.flow.transform
import kotlinx.coroutines.launch

/**
 * The time between two updates of the notification. A chapter of many small files finishes more
 * than five a second, and the system drops the updates of an app above that rate (#762).
 */
private const val SUMMARY_SPACING_MILLIS = 500L

/** How often a summary with none after it is told again; see [runWithSummaries]. */
private const val SUMMARY_REPEAT_MILLIS = 1_000L

/** What a run of the queue ended with, and the summary of the queue before and after it. */
internal data class DownloadsRunResult(
    val end: QueueEnd,
    val before: QueueSummary?,
    val last: QueueSummary?,
) {
    /** What the result notification says, or null when the run drained nothing to tell. */
    fun toTell(): DownloadsText? {
        val finished = last?.takeIf { end == QueueEnd.DRAINED && it.hasResult() } ?: return null
        val moved = finished.done > (before?.done ?: 0u) || finished.failed > (before?.failed ?: 0u)
        return finished.text().takeIf { moved }
    }
}

/**
 * One run of the queue for a Worker or the service: Rust runs it ([Downloads.runQueue]); this
 * only forwards the summaries to [onSummary] while it runs, spaced and always the newest, and asks
 * Rust to stop when the caller is cancelled. It holds no queue logic (#331 decision 3).
 *
 * The newest summary is told again every second. The Worker and the service share one
 * notification, and the system can show the first, count-less one of either at any moment, over
 * the counts of the run that is live; [DownloadsNotices.update] puts them back (#762).
 */
internal suspend fun Downloads.runWithSummaries(onSummary: (QueueSummary) -> Unit): DownloadsRunResult =
    coroutineScope {
        val before = queueSummaries().firstOrNull()
        var last = before
        val watching =
            launch {
                spacedSummaries().collectLatest { summary ->
                    last = summary
                    while (true) {
                        onSummary(summary)
                        delay(SUMMARY_REPEAT_MILLIS)
                    }
                }
            }
        try {
            val end = runQueue()
            DownloadsRunResult(end, before, if (end == QueueEnd.DRAINED) summaryNow() ?: last else last)
        } catch (cancelled: CancellationException) {
            // The run is on the runtime of Rust, so a cancelled caller does not end it.
            stop()
            throw cancelled
        } finally {
            watching.cancel()
        }
    }

/**
 * Whether the queue has work to run now, for who ends a run to hand over what is left; false when
 * the core refuses every command, since no run could start then.
 */
internal suspend fun Downloads.isPending(): Boolean =
    try {
        queueWork().firstOrNull() == Work.PENDING
    } catch (_: ErrorCode) {
        false
    }

/**
 * The summary as a run ends. The run returns as its last chapter ends, which can be before the
 * watch was told about it, and the result notification was then lost (#762).
 */
internal suspend fun Downloads.summaryNow(): QueueSummary? =
    try {
        queueSummaries().firstOrNull()
    } catch (_: ErrorCode) {
        null
    }

/** The summaries, at most one each [SUMMARY_SPACING_MILLIS]. */
private fun Downloads.spacedSummaries(): Flow<QueueSummary> =
    queueSummaries().conflate().transform {
        emit(it)
        delay(SUMMARY_SPACING_MILLIS)
    }
