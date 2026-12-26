package com.gatuno.features.applock

import com.gatuno.core.ffi.LockStatus
import com.gatuno.core.ffi.LockStatusListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.core.ffi.UnlockAccepts
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.fakes.FakeSubscription
import kotlinx.coroutines.CompletableDeferred

/**
 * The lock of the app crate, driven by the test: each command stays open until the test ends it with
 * what the crate would answer, and [tell] is a change of the lock state.
 */
internal class ScriptedLock(
    private var status: LockStatus = LockStatus.LOCKED,
    var accepts: UnlockAccepts = UnlockAccepts.DEVICE_CREDENTIAL,
) : FakeApp() {
    private val listeners = mutableListOf<LockStatusListener>()

    /** The open and ended calls of each command, in order. */
    val unlocks = mutableListOf<CompletableDeferred<Unit>>()
    val resets = mutableListOf<CompletableDeferred<Unit>>()

    val core = FakeCore().also { it.app = this }

    override fun subscribeLockStatus(listener: LockStatusListener): Subscription {
        listeners += listener
        listener.value(status)
        return FakeSubscription()
    }

    override fun unlockAccepts(): UnlockAccepts = accepts

    override suspend fun unlock() = CompletableDeferred<Unit>().also(unlocks::add).await()

    override suspend fun resetLock() = CompletableDeferred<Unit>().also(resets::add).await()

    fun tell(next: LockStatus) {
        status = next
        listeners.forEach { it.value(next) }
    }

    /** Ends the last unlock with [failure]; the crate sets the state before it answers. */
    fun failUnlock(
        failure: Exception,
        status: LockStatus = LockStatus.LOCKED,
    ) {
        tell(status)
        unlocks.last().completeExceptionally(failure)
    }
}
