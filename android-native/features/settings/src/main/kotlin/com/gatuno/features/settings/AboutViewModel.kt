package com.gatuno.features.settings

import androidx.annotation.StringRes
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.designsystem.error.messageRes
import com.gatuno.featureapi.route.AboutRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.emptyFlow
import java.io.File

/** What became of a tap on a row of the logs. */
sealed interface LogRequest {
    /** Nothing was asked for, or it is done. */
    data object None : LogRequest

    /** The files are being listed. */
    data object Listing : LogRequest

    /** The page hands [files], newest first, to another app, as [action] says. */
    data class Ready(
        val action: LogAction,
        val files: List<File>,
    ) : LogRequest

    /** The page says [message]. */
    data class Failed(
        @param:StringRes val message: Int,
    ) : LogRequest
}

/**
 * The ViewModel of the about page (`SET-C14`). The diagnostics object of the core lists the log
 * files; the page starts the other app, so a rotation in between starts it over the new Activity.
 */
class AboutViewModel(
    core: Core,
    inputs: ScreenInputs<AboutRoute>,
) : ScreenViewModel<AboutRoute>(core, inputs) {
    private val shown = MutableStateFlow<LogRequest>(LogRequest.None)

    /** The object has a command and no state. */
    private val diagnostics =
        handle(create = { core.settings().openDiagnostics() }, current = {}, updates = { emptyFlow() })

    val request: StateFlow<LogRequest> = shown.asStateFlow()

    /** Lists the files for [action], unless an earlier tap is still at work. */
    fun ask(action: LogAction) {
        val busy = shown.value is LogRequest.Listing || shown.value is LogRequest.Ready
        if (busy) return
        shown.value = LogRequest.Listing
        diagnostics.command { shown.value = LogRequest.Ready(action, it.logFiles().paths.map(::File)) }
    }

    /** The page is done with the request; [message] says why nothing opened. */
    fun answered(
        @StringRes message: Int?,
    ) {
        shown.value = message?.let { LogRequest.Failed(it) } ?: LogRequest.None
    }

    override fun refused(error: ErrorCode) = answered(error.messageRes())
}
