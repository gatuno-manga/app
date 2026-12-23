package com.gatuno.app.logs

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import com.gatuno.app.R
import com.gatuno.core.logs.LogFileIntent
import com.gatuno.core.logs.LogFileIntents
import com.gatuno.core.logs.ProviderLogFileIntents
import com.gatuno.core.logs.logDirectory
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/** What became of an export of the log files. */
internal enum class LogExportOutcome {
    /** The share sheet is open. */
    Started,

    /** The log directory holds no file. */
    NoLogFiles,

    /** No app on the device can receive the files. */
    NoReceiver,

    /** A file could not be handed out. */
    Refused,
}

/** Sends the log files through the share sheet. A screen test replaces it with a fake. */
internal fun interface LogExport {
    suspend fun export(): LogExportOutcome
}

/**
 * The export of the init-error screen. It needs no `Core`: the files are read from the log
 * directory, whose path the shell built, newest first. The directory is listed and the URIs
 * are built on [files], off the main thread; the share sheet is started on the caller's.
 * [context] is the Activity, which the share sheet opens over.
 */
internal class ShareSheetLogExport(
    private val context: Context,
    private val intents: LogFileIntents = ProviderLogFileIntents(context),
    private val files: CoroutineDispatcher = Dispatchers.IO,
) : LogExport {
    override suspend fun export(): LogExportOutcome =
        when (val built = withContext(files) { intents.share(logFiles()) }) {
            is LogFileIntent.NoFiles -> LogExportOutcome.NoLogFiles
            is LogFileIntent.Refused -> LogExportOutcome.Refused
            is LogFileIntent.Built -> start(built.intent)
        }

    private fun logFiles(): List<File> =
        logDirectory(context)
            .listFiles { file -> file.isFile }
            .orEmpty()
            .sortedWith(compareByDescending<File> { it.lastModified() }.thenBy { it.name })

    private fun start(share: Intent): LogExportOutcome {
        val receivers = context.packageManager.queryIntentActivities(share, PackageManager.MATCH_DEFAULT_ONLY)
        if (receivers.isEmpty()) return LogExportOutcome.NoReceiver
        val chooser = Intent.createChooser(share, context.getString(R.string.app_init_error_export_logs))
        return try {
            context.startActivity(chooser)
            LogExportOutcome.Started
        } catch (_: ActivityNotFoundException) {
            LogExportOutcome.NoReceiver
        }
    }
}
