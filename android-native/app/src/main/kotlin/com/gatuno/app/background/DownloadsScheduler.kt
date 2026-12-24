package com.gatuno.app.background

import android.content.Context
import androidx.work.ExistingWorkPolicy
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

/**
 * Enqueues the unique work when "queue has work" becomes true, and does nothing while it is
 * false. [enqueue] is [enqueueDownloads] in the app; a test hands in its own.
 */
internal class DownloadsWorkWatcher(
    private val start: CoreStart,
    private val enqueue: () -> Unit,
) {
    /** Follows the value for as long as the caller lives: it returns only when Rust ends the value. */
    suspend fun watch() {
        val core = (start.awaitCore() as? CoreInit.Ready)?.core ?: return
        core.downloads().queueWork().distinctUntilChanged().collect { work ->
            if (work == Work.PENDING) enqueue()
        }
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
    context.stopService(android.content.Intent(context, DownloadsForegroundService::class.java))
    core.downloads().stopAndWait()
}
