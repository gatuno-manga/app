package com.gatuno.app.background

import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueSummary
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch

/** What a run of the queue ended with, and the last summary Rust told. */
internal data class DownloadsRunResult(
    val end: QueueEnd,
    val last: QueueSummary?,
)

/**
 * One run of the queue for a Worker or the service: Rust runs it ([Downloads.runQueue]); this
 * only forwards the summaries to [onSummary] while it runs, and asks Rust to stop when the
 * caller is cancelled. It holds no queue logic (#331 decision 3).
 */
internal suspend fun Downloads.runWithSummaries(onSummary: (QueueSummary) -> Unit): DownloadsRunResult =
    coroutineScope {
        var last: QueueSummary? = null
        val watching =
            launch {
                queueSummaries().collect {
                    last = it
                    onSummary(it)
                }
            }
        try {
            val end = runQueue()
            DownloadsRunResult(end, last)
        } catch (cancelled: CancellationException) {
            // The run is on the runtime of Rust, so a cancelled caller does not end it.
            stop()
            throw cancelled
        } finally {
            watching.cancel()
        }
    }
