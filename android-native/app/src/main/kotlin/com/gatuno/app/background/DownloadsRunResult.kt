package com.gatuno.app.background

import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueSummary
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.flow.conflate
import kotlinx.coroutines.flow.firstOrNull
import kotlinx.coroutines.launch

/**
 * The time between two updates of the notification. A chapter of many small files finishes more
 * than five a second, and the system drops the updates of an app above that rate (#762).
 */
private const val SUMMARY_SPACING_MILLIS = 500L

/** What a run of the queue ended with, and the summary of the queue once it had. */
internal data class DownloadsRunResult(
    val end: QueueEnd,
    val last: QueueSummary?,
)

/**
 * One run of the queue for a Worker or the service: Rust runs it ([Downloads.runQueue]); this
 * only forwards the summaries to [onSummary] while it runs, at most one each [SUMMARY_SPACING_MILLIS]
 * and always the newest, and asks Rust to stop when the
 * caller is cancelled. It holds no queue logic (#331 decision 3).
 */
internal suspend fun Downloads.runWithSummaries(onSummary: (QueueSummary) -> Unit): DownloadsRunResult =
    coroutineScope {
        var last: QueueSummary? = null
        val watching =
            launch {
                queueSummaries().conflate().collect {
                    last = it
                    onSummary(it)
                    delay(SUMMARY_SPACING_MILLIS)
                }
            }
        try {
            val end = runQueue()
            // Read again: the run returns as its last chapter ends, which can be before the watch
            // was told about it, and the result notification was then lost (#762).
            DownloadsRunResult(end, queueSummaries().firstOrNull() ?: last)
        } catch (cancelled: CancellationException) {
            // The run is on the runtime of Rust, so a cancelled caller does not end it.
            stop()
            throw cancelled
        } finally {
            watching.cancel()
        }
    }
