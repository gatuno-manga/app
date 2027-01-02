package com.gatuno.app.trust

import android.app.Activity
import androidx.annotation.MainThread
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Deferred
import kotlinx.coroutines.Job
import kotlinx.coroutines.async
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * How long the app must have been unseen before the process ends: the system takes the saved state
 * of a stopped Activity just after `onStop`.
 */
internal const val UNSEEN_MILLIS = 1_000L

/**
 * A broadcast that arrives this soon after the app appeared is one the system held back while the
 * app was away, not one about something done beside it.
 */
internal const val APPEAR_MILLIS = 5_000L

/** How long a restart in front waits for running work before it waits for the app to be left. */
internal const val FRONT_WAIT_MILLIS = 3_000L

/**
 * Ends the process when the CAs of the device changed (#924). rustls-platform-verifier reads them
 * once per process and has no way to read them again (0.7.1), so only the next process trusts a CA
 * that was installed, and stops trusting one that was removed.
 *
 * The system's broadcast is what says to look ([storeChanged]); nothing is compared without it. A
 * change is the CAs being other than those of the start of the process. Android 14 keeps the
 * broadcast from a cached process until it is used again, so it arrives in one of two moments:
 *
 * - Nothing of the app is seen: the process ends.
 * - The app has just appeared: an empty Activity covers it, which has the system save the state of
 *   the one below, and then the process ends as above. The system opens that one again, from its
 *   state, in a new process.
 *
 * An app that was on screen when the store changed is left alone until it is left. In every case the
 * running work is waited for, and the process ends once at most.
 */
internal class CaChangeRestart(
    private val scope: CoroutineScope,
    private val io: CoroutineDispatcher,
    private val process: TrustingProcess,
) : StartAndStopCallbacks {
    private var atStart: Deferred<Set<String>>? = null
    private var started = 0
    private var left = true
    private var appearedAt = 0L
    private var front: Activity? = null
    private var changed = false
    private var covered = false
    private var ending: Job? = null

    /** Reads the CAs of the start of the process. Called once, before the verifier reads them. */
    @MainThread
    fun remember() {
        atStart = scope.async(io) { process.cas() }
    }

    /** The system says the CA store changed. [done] is called once the CAs were compared. */
    @MainThread
    fun storeChanged(done: () -> Unit) {
        scope.launch {
            val before = atStart?.await()
            if (withContext(io) { process.cas() } != before) changed = true
            done()
            consider()
        }
    }

    override fun onActivityStarted(activity: Activity) {
        if (activity is ShowsNothing) return
        front = activity
        if (started++ > 0) return
        // An Activity that appeared keeps the process: nothing is ended by time while one is seen.
        ending?.cancel()
        if (left) appearedAt = process.now()
        left = false
        consider()
    }

    override fun onActivityStopped(activity: Activity) {
        if (activity is ShowsNothing) return
        if (--started > 0) return
        front = null
        // One that is replaced for a new configuration starts again without the app being left.
        if (!activity.isChangingConfigurations) appLeft()
    }

    private fun appLeft() {
        left = true
        ending?.cancel()
        consider()
    }

    private fun consider() {
        if (!changed || ending?.isActive == true) return
        val activity = front
        ending =
            when {
                started == 0 && left -> scope.launch { endUnseen() }
                activity != null && !covered && appearedJustNow() -> scope.launch { coverFirst(activity) }
                else -> null
            }
    }

    private fun appearedJustNow() = process.now() - appearedAt < APPEAR_MILLIS

    private suspend fun endUnseen() {
        delay(UNSEEN_MILLIS)
        // Work that began while the last was saved is waited for again.
        do {
            process.settle()
            if (!process.mayEnd()) return
            process.beforeEnd()
        } while (!process.idle)
        process.end()
    }

    private suspend fun coverFirst(activity: Activity) {
        withTimeoutOrNull(FRONT_WAIT_MILLIS) { process.settle() } ?: return
        if (!process.mayEnd() || !process.idle) return
        covered = true
        process.cover(activity)
    }
}
