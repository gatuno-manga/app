package com.gatuno.app.background

import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkInfo
import androidx.work.WorkManager
import androidx.work.await
import kotlinx.coroutines.flow.first
import java.util.concurrent.TimeUnit

/** The work of chapters that wait for the server; also its tag, which says so to the Worker. */
internal const val HELD_WORK_NAME = "downloads-held"

/** The work of chapters that wait for an unmetered network; also its tag, which says so to the Worker. */
internal const val HELD_UNMETERED_WORK_NAME = "downloads-held-unmetered"

/**
 * The work that runs the queue once more after a Worker that could not end it: the init failed, or the
 * queue kept filling up. It has a name of its own, so that what is enqueued to run now does not wait
 * behind it; also its tag, which says so to the Worker.
 */
internal const val QUEUE_AGAIN_WORK_NAME = "downloads-queue-again"

/** The first wait of a work that comes back; it doubles from there. */
internal const val HELD_FIRST_WAIT_SECONDS = 30L

/** The longest of those waits: 5 hours. */
internal const val HELD_LONGEST_WAIT_SECONDS = 18_000L

private const val MOST_DOUBLINGS = 10

/** Why a work comes back, with how many times in a row it did for that; kept in a tag of the work. */
internal enum class ComesBack(
    private val tag: String,
) {
    /** It looked, and what it waits for is not there yet. */
    TRIED("downloads-tries:"),

    /** Another run was live, so it did not look: that says nothing of what its chapters wait for. */
    BUSY("downloads-busy:"),
    ;

    fun tagOf(times: Int): String = "$tag$times"

    /** How many times in a row the work with [tags] came back for this. */
    fun timesOf(tags: Collection<String>): Int =
        tags.firstOrNull { it.startsWith(tag) }?.removePrefix(tag)?.toIntOrNull() ?: 0
}

/** The wait of a work after so many [tries] in a row: none for the first, then 30 s and twice as long each time. */
internal fun heldWaitSeconds(tries: Int): Long =
    if (tries <= 0) {
        0
    } else {
        // Ten doublings are past the longest wait, and more would leave the range of the number.
        (HELD_FIRST_WAIT_SECONDS shl (tries - 1).coerceAtMost(MOST_DOUBLINGS)).coerceAtMost(HELD_LONGEST_WAIT_SECONDS)
    }

/**
 * Leaves a new work under [name] behind the one with [tags] that runs now. It waits longer for each
 * time in a row that one came back for the same [reason].
 *
 * It is not `Result.retry()`, which can lose the work for good (#864). WorkManager ends every run by
 * cancelling the job of its id and scheduling what is not scheduled yet. When anything else is
 * enqueued or cancelled just before that, the retried work already got its next job: that one is
 * cancelled, the work still counts as scheduled, and nothing starts it until the app is opened. The
 * queue changes its value as such a run ends, so it did happen. A new work has an id of its own.
 */
internal suspend fun WorkManager.waitAgain(
    name: String,
    tags: Collection<String>,
    reason: ComesBack,
) {
    if (unfinished(name).none { it.isWaiting() }) enqueueWaiting(name, reason, reason.timesOf(tags) + 1)
}

/** The network that the work under [name] needs. */
private fun networkOf(name: String): NetworkType =
    when (name) {
        HELD_WORK_NAME -> NetworkType.CONNECTED
        HELD_UNMETERED_WORK_NAME -> NetworkType.UNMETERED
        else -> NetworkType.NOT_REQUIRED
    }

/**
 * Makes sure that a work under [name] waits, now that the queue is held. One that waits already stays
 * as it is, with what is left of its wait; one that is running may have read the queue for the last
 * time, so another waits behind it, as the next of its tries, and never more than one.
 *
 * One that waits because it found another run live gives way to a new one with the first wait: that
 * run may have taken hours, and the chapters are held only since now (#864).
 */
internal suspend fun WorkManager.enqueueHeld(name: String) {
    val unfinished = unfinished(name)
    val waiting = unfinished.filter { it.isWaiting() }
    when {
        waiting.any { ComesBack.BUSY.timesOf(it.tags) > 0 } -> {
            // The one that left it is about to end, and a replacement would cancel it.
            getWorkInfosForUniqueWorkFlow(name).first { works -> works.none { it.state == WorkInfo.State.RUNNING } }
            enqueueWaiting(name, ComesBack.TRIED, 1)
        }
        waiting.isEmpty() ->
            enqueueWaiting(name, ComesBack.TRIED, unfinished.maxOfOrNull { ComesBack.TRIED.timesOf(it.tags) + 1 } ?: 0)
    }
}

/** Enqueues a work under [name] behind the one that runs, in the place of any that waits when none does. */
private suspend fun WorkManager.enqueueWaiting(
    name: String,
    reason: ComesBack,
    times: Int,
) {
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .addTag(name)
            .addTag(reason.tagOf(times))
            .setConstraints(Constraints.Builder().setRequiredNetworkType(networkOf(name)).build())
            .setInitialDelay(heldWaitSeconds(times), TimeUnit.SECONDS)
            .build()
    val isRunning = unfinished(name).any { it.state == WorkInfo.State.RUNNING }
    val policy = if (isRunning) ExistingWorkPolicy.APPEND_OR_REPLACE else ExistingWorkPolicy.REPLACE
    enqueueUniqueWork(name, policy, request).await()
}

private fun WorkInfo.isWaiting() = !state.isFinished && state != WorkInfo.State.RUNNING

/** Cancels the work under [name], unless it is running or there is none. */
internal suspend fun WorkManager.cancelWaiting(name: String) {
    val unfinished = unfinished(name)
    if (unfinished.isNotEmpty() &&
        unfinished.none { it.state == WorkInfo.State.RUNNING }
    ) {
        cancelUniqueWork(name).await()
    }
}

private suspend fun WorkManager.unfinished(name: String): List<WorkInfo> =
    getWorkInfosForUniqueWorkFlow(name).first().filter { !it.state.isFinished }
