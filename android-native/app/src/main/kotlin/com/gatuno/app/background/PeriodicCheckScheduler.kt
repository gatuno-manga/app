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
import java.util.concurrent.TimeUnit

internal const val PERIODIC_CHECK_WORK_NAME = "new-chapter-check"

/** How often the system may run the check for new chapters (`DOWN-C17`). */
internal const val PERIODIC_CHECK_HOURS = 6L

/**
 * Carries out "periodic check wanted" with WorkManager: while some book has automatic download on,
 * one unique periodic work runs every 6 hours on a connected network; when none has, it is
 * cancelled. The work is kept when it is scheduled already, so its period is not restarted by
 * every start of the app.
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

private fun periodicCheckRequest() =
    PeriodicWorkRequestBuilder<PeriodicCheckWorker>(PERIODIC_CHECK_HOURS, TimeUnit.HOURS)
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
