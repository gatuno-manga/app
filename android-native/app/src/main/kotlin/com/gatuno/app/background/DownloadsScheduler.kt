package com.gatuno.app.background

import android.content.Context
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.await
import com.gatuno.app.startup.CoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Work
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.flow.first
import java.util.concurrent.TimeUnit

internal const val DOWNLOADS_WORK_NAME = "downloads-queue"

/**
 * The one unique work that runs the queue: input-free, since the Worker asks Rust what to do, and
 * expedited so that the system starts it soon, also with the app in the background.
 *
 * It is appended to a Worker that is still there. One that has read the queue for the last time and
 * is finishing would not run what became ready since, and a kept work was dropped then (#764,
 * #762). An appended one that finds the queue already run ends at once.
 */
internal fun enqueueDownloads(context: Context) {
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            .build()
    WorkManager
        .getInstance(
            context,
        ).enqueueUniqueWork(DOWNLOADS_WORK_NAME, ExistingWorkPolicy.APPEND_OR_REPLACE, request)
}

/** The work of chapters that wait for the server; also its tag, which says so to the Worker. */
internal const val HELD_WORK_NAME = "downloads-held"

/** The work of chapters that wait for an unmetered network; also its tag, which says so to the Worker. */
internal const val HELD_UNMETERED_WORK_NAME = "downloads-held-unmetered"

/** When a work of held chapters that found another run live comes back: the first step of the backoff. */
internal const val HELD_AFTER_BUSY_SECONDS = 30L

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
 * Carries out a [DownloadsSchedule] with WorkManager. While the process lives, Rust lets held
 * chapters go by itself when their cause passes (#852) and the queue asks for a run. For when it
 * does not live, a held queue is a unique work, one for each cause, that the system starts when its
 * network constraint is met: Rust re-reads the network, the server and the rules in that short run,
 * releases what it can and ends by itself when nothing is ready, so no service is kept up for
 * chapters that cannot start (`DOWN-O3`, `DOWN-G3`).
 *
 * No constraint stands for the server, so a run that finds the queue still held for the cause of
 * its work is tried again with the backoff of WorkManager ([DownloadsWorker]): 30 seconds, then
 * twice as long each time, up to 5 hours. A work that waits like that is therefore left alone when
 * the queue goes on and is held once more: a new one would run at once, and a server that answers
 * the check and nothing else would be asked again without a pause. A queue with nothing left
 * removes it.
 *
 * A held work that is running is never cancelled: it may be the one that empties the queue or
 * holds it again, and it ends by itself (#762).
 */
internal suspend fun applyDownloadsSchedule(
    context: Context,
    schedule: DownloadsSchedule,
) {
    val work = WorkManager.getInstance(context)
    when (schedule) {
        DownloadsSchedule.RUN_NOW -> enqueueDownloads(context)
        DownloadsSchedule.WAIT_FOR_CONNECTION -> {
            work.enqueueHeld(HELD_WORK_NAME)
            work.cancelWaiting(HELD_UNMETERED_WORK_NAME)
        }
        DownloadsSchedule.WAIT_FOR_UNMETERED -> {
            work.enqueueHeld(HELD_UNMETERED_WORK_NAME)
            work.cancelWaiting(HELD_WORK_NAME)
        }
        DownloadsSchedule.NOTHING -> {
            work.cancelWaiting(HELD_WORK_NAME)
            work.cancelWaiting(HELD_UNMETERED_WORK_NAME)
        }
    }
}

/**
 * Lets the work under [name], which runs now and found another run live, come back as a new one. That
 * says nothing about the cause its chapters wait for, so it must not count in the backoff: a run of
 * hours would leave the next hold waiting for hours too (#864).
 */
internal suspend fun waitAgain(
    context: Context,
    name: String,
) = WorkManager.getInstance(context).enqueueHeld(name, HELD_AFTER_BUSY_SECONDS)

/** The network that the cause of the work under [name] needs. */
private fun networkOf(name: String): NetworkType =
    if (name == HELD_UNMETERED_WORK_NAME) NetworkType.UNMETERED else NetworkType.CONNECTED

/**
 * Makes sure that a work under [name] waits. One that waits already stays as it is, with its
 * backoff; one that is running may have read the queue for the last time, so another waits behind
 * it, and never more than one.
 */
private suspend fun WorkManager.enqueueHeld(
    name: String,
    delaySeconds: Long = 0,
) {
    val states = unfinished(name)
    if (states.any { it != WorkInfo.State.RUNNING }) return
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .addTag(name)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(networkOf(name)).build())
            .setInitialDelay(delaySeconds, TimeUnit.SECONDS)
            .build()
    val policy = if (states.isEmpty()) ExistingWorkPolicy.REPLACE else ExistingWorkPolicy.APPEND_OR_REPLACE
    enqueueUniqueWork(name, policy, request).await()
}

/** Cancels the work under [name], unless it is running. */
private suspend fun WorkManager.cancelWaiting(name: String) {
    if (WorkInfo.State.RUNNING !in unfinished(name)) cancelUniqueWork(name).await()
}

private suspend fun WorkManager.unfinished(name: String): List<WorkInfo.State> =
    getWorkInfosForUniqueWorkFlow(name).first().map { it.state }.filter { !it.isFinished }

/**
 * Follows "what the queue asks of a run" and hands each change to [apply]: [applyDownloadsSchedule]
 * in the app; a test hands in its own.
 */
internal class DownloadsWorkWatcher(
    private val start: CoreStart,
    private val apply: suspend (DownloadsSchedule) -> Unit,
) {
    /**
     * Follows the value for as long as the caller lives: it returns only when Rust ends the value.
     *
     * Rust tells a value only when it changed, and the flow keeps the newest alone: the same value
     * again is a change there and back whose middle was missed, such as a chapter queued as the
     * queue went idle, and is applied again (#776).
     */
    suspend fun watch() {
        val core = (start.awaitCore() as? CoreInit.Ready)?.core ?: return
        core
            .downloads()
            .queueWork()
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
    WorkManager.getInstance(context).cancelUniqueWork(HELD_UNMETERED_WORK_NAME).await()
    WorkManager.getInstance(context).cancelUniqueWork(PERIODIC_CHECK_WORK_NAME).await()
    context.stopService(android.content.Intent(context, DownloadsForegroundService::class.java))
    core.downloads().stopAndWait()
}
