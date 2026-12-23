package com.gatuno.core.logs

import android.content.ClipData
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import com.gatuno.core.config.StoragePaths
import java.io.File
import java.io.IOException

/** The MIME type of a log file. */
private const val LOG_MIME_TYPE = "text/plain"

/** The label of the clip that carries the URIs; no user sees it. */
private const val CLIP_LABEL = "logs"

/** The directory the log files are in. It is a path of the config record, so it needs no `Core`. */
fun logDirectory(context: Context): File = File(StoragePaths.under(context.noBackupFilesDir).logDir.value)

/**
 * The authority of the one provider for log files, which the manifest of `:app` declares as
 * `${applicationId}.logs`.
 */
fun logFileAuthority(context: Context): String = "${context.packageName}.logs"

/** The content URI of a log file, or the refusal of a file that is not one. */
sealed interface LogFileUri {
    /** [uri] is a `content://` URI of the log-file provider. It carries no grant by itself. */
    data class Content(
        val uri: Uri,
    ) : LogFileUri

    /** [file] is outside the log directory, so it gets no URI. */
    data class Refused(
        val file: File,
    ) : LogFileUri
}

/** An intent over log files, or why none was built. */
sealed interface LogFileIntent {
    /** [intent] carries content URIs of the log-file provider with the read grant and no write grant. */
    data class Built(
        val intent: Intent,
    ) : LogFileIntent

    /** [file] is outside the log directory, so nothing was built. */
    data class Refused(
        val file: File,
    ) : LogFileIntent

    /** There was no file to share. */
    data object NoFiles : LogFileIntent
}

/**
 * Builds what hands log files to another app (#564): the content URI of a file, the share
 * intent and the intent that opens one file in a viewer. The init-error screen and the log
 * export of settings (#425) both use it, so there is one provider for log files and one place
 * that decides the grant. A test of another module replaces it with a fake.
 *
 * It builds and never starts: the caller wraps the share intent in a chooser and starts it.
 */
interface LogFileIntents {
    /** The content URI of [file]. */
    fun uri(file: File): LogFileUri

    /** The intent that sends [files], in their order, through the share sheet. */
    fun share(files: List<File>): LogFileIntent

    /** The intent that opens [file] in an external viewer. */
    fun view(file: File): LogFileIntent
}

/** [LogFileIntents] over the `FileProvider` of `:app`, limited to [logDirectory]. */
class ProviderLogFileIntents(
    private val context: Context,
) : LogFileIntents {
    private val directory = logDirectory(context)

    override fun uri(file: File): LogFileUri {
        if (!file.isInside(directory)) return LogFileUri.Refused(file)
        return try {
            LogFileUri.Content(FileProvider.getUriForFile(context, logFileAuthority(context), file))
        } catch (_: IllegalArgumentException) {
            // The provider's own paths do not cover the file.
            LogFileUri.Refused(file)
        }
    }

    override fun share(files: List<File>): LogFileIntent {
        val answers = files.map(::uri)
        val refused = answers.filterIsInstance<LogFileUri.Refused>().firstOrNull()
        return when {
            files.isEmpty() -> LogFileIntent.NoFiles
            refused != null -> LogFileIntent.Refused(refused.file)
            else -> LogFileIntent.Built(shareIntent(answers.filterIsInstance<LogFileUri.Content>().map { it.uri }))
        }
    }

    override fun view(file: File): LogFileIntent =
        when (val answer = uri(file)) {
            is LogFileUri.Refused -> LogFileIntent.Refused(file)
            is LogFileUri.Content ->
                LogFileIntent.Built(
                    Intent(Intent.ACTION_VIEW).setDataAndType(answer.uri, LOG_MIME_TYPE).readOnly(listOf(answer.uri)),
                )
        }

    /** One file is a plain send, which more apps accept than a send of several. */
    private fun shareIntent(uris: List<Uri>): Intent {
        val intent =
            if (uris.size == 1) {
                Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris.first())
            } else {
                Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, ArrayList(uris))
            }
        return intent.setType(LOG_MIME_TYPE).readOnly(uris)
    }
}

/**
 * Grants read, and only read, on [uris]. The grant flag covers the data and the clip of an
 * intent, not its extras, so the URIs are also the clip.
 */
private fun Intent.readOnly(uris: List<Uri>): Intent {
    val clip = ClipData.newRawUri(CLIP_LABEL, uris.first())
    uris.drop(1).forEach { clip.addItem(ClipData.Item(it)) }
    clipData = clip
    return addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
}

/** True when the file is below [directory] once links and `..` are resolved. */
private fun File.isInside(directory: File): Boolean =
    try {
        val resolved = canonicalFile.toPath()
        val root = directory.canonicalFile.toPath()
        resolved != root && resolved.startsWith(root)
    } catch (_: IOException) {
        false
    }
