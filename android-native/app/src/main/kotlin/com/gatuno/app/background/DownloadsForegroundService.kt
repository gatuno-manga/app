package com.gatuno.app.background

import android.content.Context
import android.content.Intent
import android.util.Log
import com.gatuno.app.startup.CoreStart
import com.gatuno.app.startup.ProcessCoreStart
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Downloads
import com.gatuno.core.ffi.QueueEnd

/**
 * The `dataSync` foreground service of the downloads (#569). The Activity starts it while it is
 * visible, which the system allows; with the app closed the Worker ([DownloadsWorker]) runs the
 * same queue. It holds no logic: it shows the notification before it waits for `Core`
 * ([CoreForegroundService]), asks Rust to run the queue, and ends when Rust says it is done.
 * Rust allows one run at a time, so a service and a Worker that start together do not collide:
 * the second answers [QueueEnd.BUSY] and ends.
 *
 * The system gives a `dataSync` service a time limit. [onTimeout] stops the run, which persists
 * as the records Rust keeps, and hands what is left to WorkManager.
 */
internal open class DownloadsForegroundService(
    startOf: (Context) -> CoreStart = ::ProcessCoreStart,
) : CoreForegroundService(startOf) {
    @Volatile private var running: Downloads? = null

    private val notices by lazy { DownloadsNotices(this) }

    override fun foregroundNotice(): ForegroundNotice = notices.ongoing(DownloadsText.Starting)

    override suspend fun onCommand(
        core: Core,
        startId: Int,
    ) {
        val downloads = core.downloads()
        running = downloads
        try {
            val result =
                downloads.runWithSummaries { summary ->
                    if (summary.isActive()) notices.update(summary.text())
                }
            val last = result.last
            if (result.end == QueueEnd.DRAINED && last?.hasResult() == true) notices.post(last.text())
        } finally {
            running = null
            stopSelf(startId)
        }
    }

    /** The time limit of a `dataSync` service (API 35 and later): stop the run and hand the rest to WorkManager. */
    override fun onTimeout(
        startId: Int,
        fgsType: Int,
    ) {
        running?.stop()
        enqueueDownloads(applicationContext)
        stopSelf(startId)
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
