package com.gatuno.app.trust

import android.app.Activity
import androidx.annotation.MainThread
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * How long the app must have been unseen before the process ends: the system takes the saved state
 * of a stopped Activity just after `onStop`.
 */
internal const val UNSEEN_MILLIS = 1_000L

/**
 * A process that nothing of was seen for this long after its start was started for something else,
 * a work or a broadcast, and may be old by the time its first Activity starts.
 */
internal const val HEADLESS_MILLIS = 5_000L

/**
 * Ends the process when the CAs of the device changed (#924). rustls-platform-verifier reads them
 * once per process and has no way to read them again (0.7.1), so only the next process trusts a CA
 * that was installed, and stops trusting one that was removed, for a new connection and for one
 * that is open.
 *
 * A change is the CAs being other than those of the start of the process. It is looked for at two
 * moments, since the system's broadcast alone is not enough: Android 14 keeps it from a cached
 * process until the app is used again.
 *
 * - The system says the store changed ([storeChanged]) and nothing of the app is seen: [TrustingProcess.beforeEnd]
 *   leaves the system what is to go on in the next process, and [TrustingProcess.end] ends this one.
 * - The app comes to the front: it returns to it, or opens in a process that ran with nothing seen.
 *   The process ends at once, inside `onStart`: before the
 *   Activity resumes the system still holds its saved state, and opens it again from it in a new
 *   process.
 *
 * An app that is seen while the store changes is never closed in front of the user: it ends when it
 * is left, or when it comes back.
 */
internal class CaChangeRestart(
    private val scope: CoroutineScope,
    private val io: CoroutineDispatcher,
    private val process: TrustingProcess,
) : StartAndStopCallbacks {
    /** Null until read: a process that has not read them yet is too young to be out of date. */
    @Volatile private var atStart: Set<String>? = null
    private var reading: Job? = null
    private var started = 0
    private var unseen = false
    private var changed = false
    private var ending: Job? = null

    /** Reads the CAs of the start of the process. Called once, before the verifier reads them. */
    @MainThread
    fun remember() {
        val read = scope.launch(io) { atStart = process.cas() }
        reading = read
        scope.launch {
            read.join()
            delay(HEADLESS_MILLIS)
            if (started == 0) unseen = true
        }
    }

    /** The system says the CA store changed. [done] is called when there is nothing more to wait for. */
    @MainThread
    fun storeChanged(done: () -> Unit) {
        scope.launch {
            reading?.join()
            val now = withContext(io) { process.cas() }
            if (differs(now)) changed = true
            endWhenUnseen()?.join()
            done()
        }
    }

    private fun differs(now: Set<String>): Boolean = atStart.let { it != null && it != now }

    /**
     * On the main thread on purpose, the read included (a few milliseconds, on a return to the app
     * alone): the process has to end before this `onStart` is over, or the saved state is dropped.
     */
    override fun onActivityStarted(activity: Activity) {
        val appears = started++ == 0 && unseen
        unseen = false
        // An Activity that started keeps the process: nothing is ended by time while one is seen.
        ending?.cancel()
        if (appears && (changed || differs(process.cas()))) process.end()
    }

    override fun onActivityStopped(activity: Activity) {
        started--
        // One that is replaced for a new configuration starts again without the app having been left.
        if (started == 0 && !activity.isChangingConfigurations) {
            unseen = true
            endWhenUnseen()
        }
    }

    private fun endWhenUnseen(): Job? {
        if (!changed || started > 0) return null
        return ending?.takeIf { it.isActive }
            ?: scope
                .launch {
                    delay(UNSEEN_MILLIS)
                    process.beforeEnd()
                    process.end()
                }.also { ending = it }
    }
}
