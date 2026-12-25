package com.gatuno.app.background

import android.content.Context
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

/** The wait of a work of held chapters before its first try again; it doubles from there. */
internal const val HELD_FIRST_WAIT_SECONDS = 30L

/** The longest of those waits: 5 hours. */
internal const val HELD_LONGEST_WAIT_SECONDS = 18_000L

private const val MOST_DOUBLINGS = 10

/** Says in a tag how many tries in a row came before a work of held chapters. */
private const val HELD_TRIES_TAG = "downloads-held-tries:"

/** How many tries in a row came before the work of held chapters with these tags. */
internal fun Collection<String>.heldTries(): Int =
    firstOrNull { it.startsWith(HELD_TRIES_TAG) }?.removePrefix(HELD_TRIES_TAG)?.toIntOrNull() ?: 0

/** The wait of a work after so many [tries] in a row: none for the first, then 30 s and twice as long each time. */
internal fun heldWaitSeconds(tries: Int): Long =
    if (tries <= 0) {
        0
    } else {
        // Ten doublings are past the longest wait, and more would leave the range of the number.
        (HELD_FIRST_WAIT_SECONDS shl (tries - 1).coerceAtMost(MOST_DOUBLINGS)).coerceAtMost(HELD_LONGEST_WAIT_SECONDS)
    }

/**
 * Leaves a new work under [name] behind the one that runs now, which waits as long as so many [tries]
 * in a row ask for.
 *
 * It is not `Result.retry()`, which can lose the work for good (#864). WorkManager ends every run by
 * cancelling the job of its id and scheduling what is not scheduled yet. When anything else is
 * enqueued or cancelled just before that, the retried work already got its next job: that one is
 * cancelled, the work still counts as scheduled, and nothing starts it until the app is opened. The
 * queue changes its value as such a run ends, so it did happen. A new work has an id of its own.
 */
internal suspend fun waitAgain(
    context: Context,
    name: String,
    tries: Int,
) = WorkManager.getInstance(context).enqueueHeld(name, tries)

/** The network that the cause of the work under [name] needs. */
private fun networkOf(name: String): NetworkType =
    if (name == HELD_UNMETERED_WORK_NAME) NetworkType.UNMETERED else NetworkType.CONNECTED

/**
 * Makes sure that a work under [name] waits. One that waits already stays as it is, with what is left
 * of its wait; one that is running may have read the queue for the last time, so another waits behind
 * it, as the next of its [tries], and never more than one.
 */
internal suspend fun WorkManager.enqueueHeld(
    name: String,
    tries: Int? = null,
) {
    val unfinished = unfinished(name)
    if (unfinished.any { it.state != WorkInfo.State.RUNNING }) return
    val before = tries ?: unfinished.maxOfOrNull { it.tags.heldTries() + 1 } ?: 0
    val request =
        OneTimeWorkRequestBuilder<DownloadsWorker>()
            .addTag(name)
            .addTag("$HELD_TRIES_TAG$before")
            .setConstraints(Constraints.Builder().setRequiredNetworkType(networkOf(name)).build())
            .setInitialDelay(heldWaitSeconds(before), TimeUnit.SECONDS)
            .build()
    val policy = if (unfinished.isEmpty()) ExistingWorkPolicy.REPLACE else ExistingWorkPolicy.APPEND_OR_REPLACE
    enqueueUniqueWork(name, policy, request).await()
}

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
