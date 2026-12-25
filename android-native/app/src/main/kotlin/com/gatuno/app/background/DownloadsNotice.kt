package com.gatuno.app.background

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import androidx.annotation.StringRes
import com.gatuno.app.R
import com.gatuno.core.ffi.QueueSummary

internal const val DOWNLOADS_CHANNEL_ID = "downloads"
internal const val DOWNLOADS_NOTIFICATION_ID = 0x4447
internal const val DOWNLOADS_RESULT_NOTIFICATION_ID = DOWNLOADS_NOTIFICATION_ID + 1

/** What the one notification of the downloads says (`DOWN-C10`), decided from the summary of the queue. */
internal sealed interface DownloadsText {
    /** The title, a string resource of `:app` (`DOWN-A3`). */
    @get:StringRes val title: Int

    /** The body, or none when there is nothing to count yet. */
    fun body(context: Context): String?

    /** Chapters are queued or running: "N of M files". */
    data class Running(
        val finished: Int,
        val planned: Int,
    ) : DownloadsText {
        override val title get() = R.string.app_downloads_notification_running_title

        override fun body(context: Context) =
            context.getString(R.string.app_downloads_notification_running_body, finished, planned)
    }

    /** Nothing is active any more and some chapters failed. */
    data class Failed(
        val failed: Int,
        val total: Int,
    ) : DownloadsText {
        override val title get() = R.string.app_downloads_notification_error_title

        override fun body(context: Context) =
            context.getString(R.string.app_downloads_notification_error_body, failed, total)
    }

    /** Nothing is active any more and every chapter that ran is done. */
    data class Finished(
        val done: Int,
    ) : DownloadsText {
        override val title get() = R.string.app_downloads_notification_complete_title

        override fun body(context: Context) = context.getString(R.string.app_downloads_notification_complete_body, done)
    }

    /** The service is up and Rust has not told the queue yet. */
    data object Starting : DownloadsText {
        override val title get() = R.string.app_downloads_notification_running_title

        override fun body(context: Context): String? = null
    }
}

/** True while a chapter is queued or running. */
internal fun QueueSummary.isActive(): Boolean = queued + running > 0u

/** Whether a run that ended leaves something to tell: a chapter finished or failed. */
internal fun QueueSummary.hasResult(): Boolean = !isActive() && (done > 0u || failed > 0u)

/** The text for [this] summary; only the counts of Rust are used, nothing is computed here. */
internal fun QueueSummary.text(): DownloadsText =
    when {
        isActive() -> DownloadsText.Running(filesFinished.toInt(), filesPlanned.toInt())
        failed > 0u -> DownloadsText.Failed(failed.toInt(), (failed + done).toInt())
        else -> DownloadsText.Finished(done.toInt())
    }

/** Builds the channel and the notifications of the downloads. */
internal class DownloadsNotices(
    private val context: Context,
) {
    private val manager get() = context.getSystemService(NotificationManager::class.java)

    /** Creates the channel; calling it again changes nothing. */
    fun ensureChannel() {
        val name = context.getString(R.string.app_downloads_channel_name)
        val channel = NotificationChannel(DOWNLOADS_CHANNEL_ID, name, NotificationManager.IMPORTANCE_LOW)
        manager.createNotificationChannel(channel)
    }

    /** The ongoing notification, with the "Cancel" action that pauses every active chapter. */
    fun ongoing(text: DownloadsText): ForegroundNotice {
        ensureChannel()
        val builder = builder(text).setOngoing(true)
        builder.addAction(
            Notification.Action
                .Builder(null, context.getString(R.string.app_downloads_notification_cancel), cancelIntent())
                .build(),
        )
        return ForegroundNotice(
            DOWNLOADS_NOTIFICATION_ID,
            builder.build(),
            ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC,
        )
    }

    /** The notification that stays after the run: finished or failed. */
    fun result(text: DownloadsText): Notification = builder(text).setAutoCancel(true).build()

    /** The text [update] posted last. */
    private var posted: DownloadsText? = null

    /**
     * Shows [text] as the ongoing notification, when the permission is granted; otherwise nothing
     * is shown. The same [text] again is posted only when the notification on screen says
     * something else; one the user swiped away stays away.
     */
    fun update(text: DownloadsText) {
        if (text == posted && !isOverwritten(text)) return
        posted = text
        val notice = ongoing(text)
        manager.notify(notice.id, notice.notification)
    }

    private fun isOverwritten(text: DownloadsText): Boolean {
        val shown = manager.activeNotifications.firstOrNull { it.id == DOWNLOADS_NOTIFICATION_ID } ?: return false
        return shown.notification.extras
            .getCharSequence(Notification.EXTRA_TEXT)
            ?.toString() != text.body(context)
    }

    /**
     * Removes the ongoing notification of a run that ended with no foreground service behind it.
     * The system removes the one of a foreground service with the service, and ignores this call
     * for it.
     */
    fun clearOngoing() = manager.cancel(DOWNLOADS_NOTIFICATION_ID)

    /** Shows the result of a run; the ongoing one is gone by then. */
    fun post(text: DownloadsText) {
        ensureChannel()
        manager.notify(DOWNLOADS_RESULT_NOTIFICATION_ID, result(text))
    }

    private fun builder(text: DownloadsText): Notification.Builder {
        val builder =
            Notification
                .Builder(context, DOWNLOADS_CHANNEL_ID)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(context.getString(text.title))
                .setOnlyAlertOnce(true)
        text.body(context)?.let(builder::setContentText)
        return builder
    }

    private fun cancelIntent(): PendingIntent {
        val intent = Intent(context, DownloadsCancelReceiver::class.java).setPackage(context.packageName)
        return PendingIntent.getBroadcast(
            context,
            0,
            intent,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
    }
}
