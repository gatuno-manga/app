package com.gatuno.app.startup

import androidx.annotation.StringRes
import androidx.compose.runtime.Stable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.app.R
import com.gatuno.app.logs.LogExport
import com.gatuno.app.logs.LogExportOutcome
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit

/** What the Activity shows while and after `Core` is built. */
internal sealed interface StartupState {
    /** The accessor has not answered: nothing is drawn and the system splash stays. */
    data object Starting : StartupState

    /** `Core` is built: the app is shown. */
    data class Ready(
        val core: Core,
    ) : StartupState

    /** The init failed with [error]: the init-error screen is shown, doing [busy]. */
    data class Failed(
        val error: InitException,
        val busy: InitErrorBusy = InitErrorBusy.Idle,
    ) : StartupState
}

/** What the init-error screen is doing; its actions are off while it is not [Idle]. */
internal enum class InitErrorBusy {
    Idle,
    Retrying,
    Clearing,
}

/** What the init-error screen tells the user after an action that did not do its job. */
internal enum class InitErrorNotice(
    @param:StringRes val messageRes: Int,
) {
    NoReceiver(R.string.app_init_error_notice_no_receiver),
    NoLogFiles(R.string.app_init_error_notice_no_log_files),
    ExportFailed(R.string.app_init_error_notice_export_failed),
    ClearFailed(R.string.app_init_error_notice_clear_failed),
}

/**
 * The start of the Activity (#564): it asks the accessor once and holds what to show. A failed
 * init stays failed until [retry]; nothing here asks again by itself. It holds presentation
 * state only, and none of it outlives the Activity: the accessor keeps the answer for the process.
 */
@Stable
internal class Startup(
    private val start: CoreStart,
    private val logs: LogExport,
    private val cleaner: AppDataCleaner,
) {
    var state: StartupState by mutableStateOf(StartupState.Starting)
        private set

    var notice: InitErrorNotice? by mutableStateOf(null)
        private set

    /** Waits for the accessor's answer. */
    suspend fun begin() {
        state = start.awaitCore().toState()
    }

    /** The Retry button: the one place that asks the accessor to build again. */
    suspend fun retry() {
        val failed = state as? StartupState.Failed ?: return
        if (failed.busy != InitErrorBusy.Idle) return
        notice = null
        state = failed.copy(busy = InitErrorBusy.Retrying)
        start.retry()
        state = start.awaitCore().toState()
    }

    /** The export button: the share sheet with the log files, or a notice when it cannot open. */
    suspend fun exportLogs() {
        notice =
            when (logs.export()) {
                LogExportOutcome.Started -> null
                LogExportOutcome.NoLogFiles -> InitErrorNotice.NoLogFiles
                LogExportOutcome.NoReceiver -> InitErrorNotice.NoReceiver
                LogExportOutcome.Refused -> InitErrorNotice.ExportFailed
            }
    }

    /** The confirm button of "clear app data". The system ends the process when it accepts. */
    fun clearData() {
        val failed = state as? StartupState.Failed ?: return
        if (failed.busy != InitErrorBusy.Idle) return
        notice = null
        state = failed.copy(busy = InitErrorBusy.Clearing)
        if (cleaner.clear() == ClearOutcome.Refused) {
            state = failed
            notice = InitErrorNotice.ClearFailed
        }
    }

    private fun CoreInit.toState(): StartupState =
        when (this) {
            is CoreInit.Ready -> StartupState.Ready(core)
            is CoreInit.Failed -> StartupState.Failed(error)
        }
}
