package com.gatuno.core.stream

import com.gatuno.core.ffi.App
import com.gatuno.core.ffi.AppLock
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockChoicesListener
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

/**
 * Whether a choice of the app lock went back to its default and the person was not told yet (#980).
 * See [watchFlow] for what the flow guarantees.
 */
fun AppLock.choices(): Flow<LockChoices> = watchFlow { sink -> subscribeChoices(LockChoicesRelay(sink)) }

private class LockChoicesRelay(
    private val sink: WatchSink<LockChoices>,
) : LockChoicesListener {
    override fun value(choices: LockChoices) = sink.value(choices)

    override fun closed() = sink.closed()
}
