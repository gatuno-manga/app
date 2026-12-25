package com.gatuno.features.settings

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.gatuno.core.logs.LogFileIntent
import com.gatuno.core.logs.LogFileIntents
import com.gatuno.core.logs.ProviderLogFileIntents
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File
import kotlin.coroutines.CoroutineContext

/** What the user does with the logs. */
enum class LogAction {
    /** Every file goes to the share sheet. */
    Share,

    /** The newest file opens in another app. */
    Open,
}

/**
 * Hands the log files to another app: the helper of `:core` builds the intent, with its content URIs
 * and the read grant, in [io] because it reads the file system, and [launcher] starts it.
 */
@Immutable
class LogHandOver(
    private val intents: LogFileIntents,
    private val launcher: LogLauncher,
    private val io: CoroutineContext = Dispatchers.IO,
) {
    /** Does [action] with [files], newest first. Answers the message to show, or null when an app opened. */
    @StringRes
    suspend fun start(
        action: LogAction,
        files: List<File>,
    ): Int? {
        val newest = files.firstOrNull() ?: return R.string.settings_logs_empty
        val answer =
            withContext(io) { if (action == LogAction.Share) intents.share(files) else intents.view(newest) }
        return when (answer) {
            is LogFileIntent.Built -> launch(action, answer)
            is LogFileIntent.Refused -> R.string.settings_logs_failed
            LogFileIntent.NoFiles -> R.string.settings_logs_empty
        }
    }

    private fun launch(
        action: LogAction,
        built: LogFileIntent.Built,
    ): Int? =
        when (action) {
            LogAction.Share -> R.string.settings_logs_no_receiver.takeUnless { launcher.share(built.intent) }
            LogAction.Open -> R.string.settings_logs_no_viewer.takeUnless { launcher.open(built.intent) }
        }
}

@Composable
internal fun rememberLogHandOver(): LogHandOver {
    val context = LocalContext.current
    return remember(context) { LogHandOver(ProviderLogFileIntents(context), SystemLogLauncher(context)) }
}
