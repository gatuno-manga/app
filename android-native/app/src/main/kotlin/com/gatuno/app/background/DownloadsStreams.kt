package com.gatuno.app.background

import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.PeriodicCheck
import com.gatuno.core.ffi.PeriodicCheckListener
import com.gatuno.core.ffi.QueueSummary
import com.gatuno.core.ffi.QueueSummaryListener
import com.gatuno.core.ffi.QueueWorkListener
import com.gatuno.core.ffi.Work
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import kotlinx.coroutines.flow.Flow

/** Whether the queue has work (#569), as a flow: the current value first, then each change. */
internal fun Downloads.queueWork(): Flow<Work> = watchFlow { sink -> subscribeQueueWork(WorkRelay(sink)) }

/** Whether the periodic check of new chapters is wanted (#570), as a flow: the current value, then each change. */
internal fun Downloads.periodicCheck(): Flow<PeriodicCheck> =
    watchFlow { sink -> subscribePeriodicCheck(PeriodicRelay(sink)) }

/** The counts and progress of the queue, as a flow: the current value first, then each change. */
internal fun Downloads.queueSummaries(): Flow<QueueSummary> =
    watchFlow { sink -> subscribeQueueSummary(SummaryRelay(sink)) }

private class WorkRelay(
    private val sink: WatchSink<Work>,
) : QueueWorkListener {
    override fun value(work: Work) = sink.value(work)

    override fun closed() = sink.closed()
}

private class SummaryRelay(
    private val sink: WatchSink<QueueSummary>,
) : QueueSummaryListener {
    override fun value(summary: QueueSummary) = sink.value(summary)

    override fun closed() = sink.closed()
}

private class PeriodicRelay(
    private val sink: WatchSink<PeriodicCheck>,
) : PeriodicCheckListener {
    override fun value(wanted: PeriodicCheck) = sink.value(wanted)

    override fun closed() = sink.closed()
}
