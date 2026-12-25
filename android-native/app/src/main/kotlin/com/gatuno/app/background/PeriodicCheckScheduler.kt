package com.gatuno.app.background

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import com.gatuno.app.startup.CoreStart
import com.gatuno.core.ffi.PeriodicCheck
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.first
import java.util.UUID
import java.util.concurrent.TimeUnit

internal const val PERIODIC_CHECK_WORK_NAME = "new-chapter-check"

/** How often the system may run the check for new chapters (`DOWN-C17`). */
internal const val PERIODIC_CHECK_HOURS = 6L

/**
 * Carries out "periodic check wanted" with WorkManager: while some book has automatic download on,
 * one unique periodic work runs every 6 hours on a connected network; when none has, it is
 * cancelled. The work is kept when it is scheduled already, so its period is not restarted by
 * every start of the app; [renewPeriodicCheck] sees to it that the kept work has a job.
 */
internal fun applyPeriodicCheck(
    context: Context,
    wanted: PeriodicCheck,
) {
    val work = WorkManager.getInstance(context)
    when (wanted) {
        PeriodicCheck.NEEDED ->
            work.enqueueUniquePeriodicWork(
                PERIODIC_CHECK_WORK_NAME,
                ExistingPeriodicWorkPolicy.KEEP,
                periodicCheckRequest(),
            )
        PeriodicCheck.NOT_NEEDED -> work.cancelUniqueWork(PERIODIC_CHECK_WORK_NAME)
    }
}

/**
 * Gives the periodic work its job again, as the app is opened. WorkManager can lose the job of a work
 * that goes on under its own id, as a periodic one always does ([waitAgain] says how): the work then
 * still counts as scheduled, [applyPeriodicCheck] keeps it, and nothing starts it (#888).
 *
 * WorkManager does not tell whether the job is there, so nothing asks: an update makes the job of the
 * work anew, also when none was lost. It keeps the id, the time the last period began and the tries
 * of a failed check, so opening the app often neither postpones the check nor adds one. A check that
 * runs goes on. With no work, or one that was cancelled, there is nothing to update and none is made.
 *
 * It belongs to the opening of the app and not to the start of the process: the system may have started
 * that for this very job, and an update as the job starts can lose it in the same way.
 */
internal suspend fun renewPeriodicCheck(context: Context) {
    val work = WorkManager.getInstance(context)
    work
        .getWorkInfosForUniqueWorkFlow(PERIODIC_CHECK_WORK_NAME)
        .first()
        .filter { !it.state.isFinished }
        .forEach { work.updateWork(periodicCheckRequest(it.id)) }
}

private fun periodicCheckRequest(id: UUID = UUID.randomUUID()) =
    PeriodicWorkRequestBuilder<PeriodicCheckWorker>(PERIODIC_CHECK_HOURS, TimeUnit.HOURS)
        .setId(id)
        .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
        .build()

/** Follows "periodic check wanted" and hands each change to [apply]. */
internal class PeriodicCheckWatcher(
    private val start: CoreStart,
    private val apply: (PeriodicCheck) -> Unit,
) {
    /** Follows the value for as long as the caller lives: it returns only when Rust ends the value. */
    suspend fun watch() {
        val core = (start.awaitCore() as? CoreInit.Ready)?.core ?: return
        core
            .downloads()
            .periodicCheck()
            .distinctUntilChanged()
            .collect { apply(it) }
    }
}
