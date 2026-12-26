package com.gatuno.core.stream

import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.LockEnabled
import com.gatuno.core.ffi.LockEnabledListener
import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.ffi.LockStatusListener
import kotlinx.coroutines.flow.Flow

/** Whether the app is locked, and whether the prompt can run (#429). See [watchFlow] for what the flow guarantees. */
fun App.lockStatus(): Flow<LockStatus> = watchFlow { sink -> subscribeLockStatus(LockStatusRelay(sink)) }

private class LockStatusRelay(
    private val sink: WatchSink<LockStatus>,
) : LockStatusListener {
    override fun value(status: LockStatus) = sink.value(status)

    override fun closed() = sink.closed()
}

/**
 * Whether the app lock is on (#429); a switch that cannot be read counts as on. See [watchFlow] for
 * what the flow guarantees.
 */
fun App.lockEnabled(): Flow<LockEnabled> = watchFlow { sink -> subscribeLockEnabled(LockEnabledRelay(sink)) }

private class LockEnabledRelay(
    private val sink: WatchSink<LockEnabled>,
) : LockEnabledListener {
    override fun value(enabled: LockEnabled) = sink.value(enabled)

    override fun closed() = sink.closed()
}
