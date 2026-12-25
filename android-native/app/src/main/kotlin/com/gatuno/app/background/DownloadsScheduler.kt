package com.gatuno.app.background

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import androidx.work.await
import com.gatuno.app.startup.CoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.flow.distinctUntilChanged

internal const val DOWNLOADS_WORK_NAME = "downloads-queue"

/**
 * The one unique work that runs the queue: input-free, since the Worker asks Rust what to do, and
 * expedited so that it may show its foreground notification when it starts from the background.
 */
internal fun enqueueDownloads(context: Context) {
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            .build()
    WorkManager.getInstance(context).enqueueUniqueWork(DOWNLOADS_WORK_NAME, ExistingWorkPolicy.KEEP, request)
}

internal const val HELD_WORK_NAME = "downloads-held"

/** What the shell does about the queue, decided from the value Rust tells. */
internal enum class DownloadsSchedule {
    /** Run the queue now. */
    RUN_NOW,

    /** Chapters wait for the server: let the system start a run when it has a connection. */
    WAIT_FOR_CONNECTION,

    /** Chapters wait for the unmetered network their rule asks for: wait for the system to have one. */
    WAIT_FOR_UNMETERED,

    /** Nothing to run or wait for. */
    NOTHING,
}

internal fun Work.schedule(): DownloadsSchedule =
    when (this) {
        Work.PENDING -> DownloadsSchedule.RUN_NOW
        Work.HELD_BY_CONNECTION -> DownloadsSchedule.WAIT_FOR_CONNECTION
        Work.HELD_BY_NETWORK -> DownloadsSchedule.WAIT_FOR_UNMETERED
        Work.IDLE -> DownloadsSchedule.NOTHING
    }

/**
 * Carries out a [DownloadsSchedule] with WorkManager. A held queue is a second unique work that the
 * system starts when its network constraint is met: Rust re-reads the network and the rules in
 * that short run, releases what it can and ends by itself when nothing is ready, so no service is
 * kept up for chapters that cannot start (`DOWN-O3`, `DOWN-G3`).
 */
internal fun applyDownloadsSchedule(
    context: Context,
    schedule: DownloadsSchedule,
) {
    val work = WorkManager.getInstance(context)
    when (schedule) {
        DownloadsSchedule.RUN_NOW -> enqueueDownloads(context)
        DownloadsSchedule.WAIT_FOR_CONNECTION -> work.enqueueHeld(NetworkType.CONNECTED)
        DownloadsSchedule.WAIT_FOR_UNMETERED -> work.enqueueHeld(NetworkType.UNMETERED)
        DownloadsSchedule.NOTHING -> work.cancelUniqueWork(HELD_WORK_NAME)
    }
}

private fun WorkManager.enqueueHeld(network: NetworkType) {
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .setConstraints(Constraints.Builder().setRequiredNetworkType(network).build())
            .build()
    // REPLACE: the cause may have changed, and the constraint with it.
    enqueueUniqueWork(HELD_WORK_NAME, ExistingWorkPolicy.REPLACE, request)
}

/**
 * Follows "what the queue asks of a run" and hands each change to [apply]: [applyDownloadsSchedule]
 * in the app; a test hands in its own.
 */
internal class DownloadsWorkWatcher(
    private val start: CoreStart,
    private val apply: (DownloadsSchedule) -> Unit,
) {
    /** Follows the value for as long as the caller lives: it returns only when Rust ends the value. */
    suspend fun watch() {
        val core = (start.awaitCore() as? CoreInit.Ready)?.core ?: return
        core
            .downloads()
            .queueWork()
            .distinctUntilChanged()
            .collect { work -> apply(work.schedule()) }
    }
}

/**
 * Cancels the Worker and the service, and waits until Rust has no run live (step 6 of the server
 * change): the shell side of the stop, then the one Rust call that returns when no transfer is left.
 */
internal suspend fun cancelDownloads(
    context: Context,
    core: Core,
) {
    WorkManager.getInstance(context).cancelUniqueWork(DOWNLOADS_WORK_NAME).await()
    WorkManager.getInstance(context).cancelUniqueWork(HELD_WORK_NAME).await()
    WorkManager.getInstance(context).cancelUniqueWork(PERIODIC_CHECK_WORK_NAME).await()
    context.stopService(android.content.Intent(context, DownloadsForegroundService::class.java))
    core.downloads().stopAndWait()
}
