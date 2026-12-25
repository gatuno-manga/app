package com.gatuno.app.background

import android.content.Context
import android.content.Intent
import android.util.Log
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.QueueEnd
import com.gatuno.core.ffi.QueueRun

/**
 * The `dataSync` foreground service of the downloads (#569). The Activity starts it while it is
 * visible, which the system allows; with the app closed the Worker ([DownloadsWorker]) runs the
 * same queue. It holds no logic: it shows the notification before it waits for `Core`
 * ([CoreForegroundService]), asks Rust to run the queue, and ends when Rust says it is done.
 * Rust allows one run at a time, so a service and a Worker that start together do not collide:
 * the second answers [QueueEnd.BUSY] and ends.
 *
 * The Activity starts it again every time it becomes visible with work in the queue. A command
 * that finds the run of this service live leaves it alone: stopping for that command would stop
 * the service, and the run with it (#762).
 *
 * The system gives a `dataSync` service a time limit. [onTimeout] stops the run, which persists
 * as the records Rust keeps, and hands what is left to WorkManager.
 */
internal open class DownloadsForegroundService(
    startOf: (Context) -> CoreStart = ::ProcessCoreStart,
) : CoreForegroundService(startOf) {
    @Volatile private var running: Downloads? = null

    /** The id of the last command: the service stops only for that one. */
    private var latest = 0

    private var timedOut = false

    private val notices by lazy { DownloadsNotices(this) }

    /** What the notification says now: a command that joins a live run shows it again as it is. */
    private var shown: DownloadsText = DownloadsText.Starting

    override fun foregroundNotice(): ForegroundNotice = notices.ongoing(shown)

    override suspend fun onCommand(
        core: Core,
        startId: Int,
    ) {
        latest = startId
        if (running != null) return
        val downloads = core.downloads()
        running = downloads
        try {
            val result =
                downloads.runWithSummaries { summary ->
                    if (summary.isActive()) notices.update(summary.text().also { shown = it })
                }
            onRunEnded(downloads, result)
        } finally {
            running = null
            stopSelf(latest)
        }
    }

    private suspend fun onRunEnded(
        downloads: Downloads,
        result: QueueRun,
    ) {
        if (result.end == QueueEnd.BUSY) return leaveNotification(downloads)
        notices.clearOngoing()
        result.outcome.text()?.let(notices::post)
        // The run is over here, so a Worker that starts at once does not find it busy. A stop that
        // was not the time limit's is a sign-out or a server change, which decide what follows.
        val handsOver = timedOut || result.end != QueueEnd.STOPPED
        if (handsOver && downloads.isPending()) enqueueDownloads(applicationContext)
    }

    /**
     * Another run is live and the notification is its own, with its progress and its Cancel: it
     * stays when this service stops. When that run ended meanwhile it could not remove a
     * notification of a foreground service, so this does.
     */
    private suspend fun leaveNotification(downloads: Downloads) {
        stopForeground(STOP_FOREGROUND_DETACH)
        if (downloads.summaryNow()?.isActive() != true) notices.clearOngoing()
    }

    /**
     * The time limit of a `dataSync` service (API 35 and later): the service leaves the foreground
     * at once, as the system asks, and the run is stopped. What is left goes to WorkManager when
     * the run has ended ([onRunEnded]), or here when none had begun.
     */
    override fun onTimeout(
        startId: Int,
        fgsType: Int,
    ) {
        stopForeground(STOP_FOREGROUND_REMOVE)
        val live = running
        if (live == null) {
            enqueueDownloads(applicationContext)
            stopSelf()
        } else {
            timedOut = true
            live.stop()
        }
    }

    internal companion object {
        /**
         * Starts the service; the system refuses it when the app is in the background, also when
         * it went there between the Activity being visible and this call. The refusal is not an
         * error: the Worker runs the queue then.
         */
        fun start(context: Context) {
            try {
                context.startForegroundService(Intent(context, DownloadsForegroundService::class.java))
            } catch (refused: IllegalStateException) {
                // ForegroundServiceStartNotAllowedException (API 31) is one of these.
                Log.w(TAG, "the downloads service may not start now; the Worker runs the queue", refused)
                enqueueDownloads(context)
            }
        }

        private const val TAG = "DownloadsService"
    }
}
