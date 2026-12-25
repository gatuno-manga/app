package com.gatuno.app.probe

import android.app.Activity
import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.await
import com.gatuno.app.background.DOWNLOADS_WORK_NAME
import com.gatuno.app.background.DownloadsForegroundService
import com.gatuno.app.background.DownloadsWorker
import com.gatuno.app.background.queueSummaries
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.BookId
import com.gatuno.core.ffi.Core
import com.gatuno.core.start.CoreInit
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import java.util.concurrent.TimeUnit

/**
 * Drives the downloads of the debug build from outside its process (#762), for `:device-tests`.
 * Those tests cannot run inside the app: an instrumented process may start a foreground service
 * from the background, which the system refuses to the app itself, and it dies with the app.
 *
 * The extras are carried out in the order of [carryOut]. The result code is `RESULT_OK` once all
 * are done, or `RESULT_CANCELED` with the failure as the data, which `am broadcast` prints. With
 * "count" the data is the chapters done and paused.
 */
internal class DownloadsProbe : BroadcastReceiver() {
    override fun onReceive(
        context: Context,
        intent: Intent,
    ) {
        val pending = goAsync()
        CoroutineScope(Dispatchers.Default).launch {
            val answer = runCatching { carryOut(context, intent) }
            val code = if (answer.isSuccess) Activity.RESULT_OK else Activity.RESULT_CANCELED
            pending.setResult(code, answer.getOrElse { "$it" }, null)
            pending.finish()
        }
    }

    private suspend fun carryOut(
        context: Context,
        intent: Intent,
    ): String {
        val core = (ProcessCoreStart(context.applicationContext).awaitCore() as CoreInit.Ready).core
        intent.getStringExtra("worker")?.let { occupyWorker(WorkManager.getInstance(context), it) }
        intent.getStringExtra("server")?.let { core.app().firstSetUp(it) }
        if (intent.hasExtra("signOut")) core.app().signOut()
        intent.getStringExtra("signIn")?.let { core.probeSignIn(it) }
        if (intent.hasExtra("allowMobileData")) core.probeAllowMobileData()
        intent.getStringExtra("download")?.let { core.probeDownloadBook(BookId(it)) }
        if (intent.hasExtra("clearNotifications")) {
            context.getSystemService(NotificationManager::class.java).cancelAll()
        }
        if (intent.hasExtra("startService")) DownloadsForegroundService.start(context.applicationContext)
        return if (intent.hasExtra("count")) core.count() else ""
    }

    private suspend fun Core.count(): String {
        val summary = downloads().queueSummaries().first()
        return "done ${summary.done} paused ${summary.paused}"
    }

    /**
     * "hold" puts a work that starts tomorrow under the name of the queue's: what the app appends
     * waits behind it, so the service of the Activity is the one that runs the queue. "free"
     * cancels it and all that waits.
     */
    private suspend fun occupyWorker(
        work: WorkManager,
        what: String,
    ) {
        if (what == "free") {
            work.cancelUniqueWork(DOWNLOADS_WORK_NAME).await()
        } else {
            val tomorrow = OneTimeWorkRequestBuilder<DownloadsWorker>().setInitialDelay(1, TimeUnit.DAYS).build()
            work.enqueueUniqueWork(DOWNLOADS_WORK_NAME, ExistingWorkPolicy.REPLACE, tomorrow).await()
        }
    }
}
