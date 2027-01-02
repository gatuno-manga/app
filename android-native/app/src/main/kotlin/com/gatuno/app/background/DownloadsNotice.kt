package com.gatuno.app.background

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import androidx.annotation.StringRes
import com.gatuno.app.MainActivity
import com.gatuno.app.R
import com.gatuno.core.ffi.QueueOutcome
import com.gatuno.core.ffi.QueueSummary

/** Asks [MainActivity] for the page of the downloads. */
internal const val ACTION_OPEN_DOWNLOADS = "com.gatuno.app.OPEN_DOWNLOADS"

internal const val DOWNLOADS_CHANNEL_ID = "downloads"
internal const val DOWNLOADS_NOTIFICATION_ID = 0x4447
internal const val DOWNLOADS_RESULT_NOTIFICATION_ID = DOWNLOADS_NOTIFICATION_ID + 1

/**
 * What the one notification of the downloads says (`DOWN-C10`): the summary of the queue while it
 * runs, the outcome of the run after it.
 */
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

    /** The run ended and [failed] of the [total] chapters that ended failed. */
    data class Failed(
        val failed: Int,
        val total: Int,
    ) : DownloadsText {
        override val title get() = R.string.app_downloads_notification_error_title

        override fun body(context: Context) =
            context.getString(R.string.app_downloads_notification_error_body, failed, total)
    }

    /** The run ended and every chapter that ended is done. */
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

/** True while a chapter is ready or running; one that is held runs nothing, so nothing is shown for it (#852). */
internal fun QueueSummary.isActive(): Boolean = queued - held + running > 0u

/** The files of the chapters of [this] active summary. */
internal fun QueueSummary.text(): DownloadsText = DownloadsText.Running(filesFinished.toInt(), filesPlanned.toInt())

/** What the notification a run leaves says, or null when it leaves none; the counts are Rust's (#826). */
internal fun QueueOutcome.text(): DownloadsText? =
    when (this) {
        QueueOutcome.Empty -> null
        is QueueOutcome.Downloaded -> DownloadsText.Finished(chapters.toInt())
        is QueueOutcome.SomeFailed -> DownloadsText.Failed(failed.toInt(), total.toInt())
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
                .setContentIntent(openIntent())
        text.body(context)?.let(builder::setContentText)
        return builder
    }

    /** A tap shows the page of the downloads, in the app that is open when there is one (#986). */
    private fun openIntent(): PendingIntent {
        val open = Intent(context, MainActivity::class.java).setAction(ACTION_OPEN_DOWNLOADS)
        open.addFlags(
            Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP,
        )
        return PendingIntent.getActivity(
            context,
            0,
            open,
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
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
