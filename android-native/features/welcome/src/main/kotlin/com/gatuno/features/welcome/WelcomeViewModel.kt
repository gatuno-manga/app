package com.gatuno.features.welcome

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FirstSetupException
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/**
 * Why a Connect failed, as the screen tells it. One case per typed failure of the first set-up
 * command (#402); the screen maps each to a string and never shows the case itself.
 */
sealed interface WelcomeFailure {
    data object InvalidUrl : WelcomeFailure

    data object Unreachable : WelcomeFailure

    data object NotGatunoServer : WelcomeFailure

    data object Tls : WelcomeFailure

    data object Redirected : WelcomeFailure

    data object RedirectedToHttps : WelcomeFailure

    data object ServerTooOld : WelcomeFailure

    data object AlreadySet : WelcomeFailure

    data object CouldNotSave : WelcomeFailure

    /** A shared code of the core: the gate refused the command or the core stopped. */
    data class Shared(
        val code: ErrorCode,
    ) : WelcomeFailure
}

/**
 * The presentation state of the form: the text as typed, whether a Connect is running and the
 * last typed failure.
 */
data class WelcomeState(
    val url: String = "",
    val connecting: Boolean = false,
    val failure: WelcomeFailure? = null,
)

/**
 * The ViewModel of the welcome screen. The feature has no Rust object, so it holds the form
 * state only and sends the first set-up command of the app crate once per Connect. The
 * crate validates, probes and saves; nothing is checked, trimmed or retried here. What the shell
 * shows after a success is the shell's rule (case (d) of #551), so a success sends nothing more.
 */
class WelcomeViewModel(
    core: Core,
    inputs: ScreenInputs<WelcomeRoute>,
) : ScreenViewModel<WelcomeRoute>(core, inputs) {
    private val form = MutableStateFlow(WelcomeState())

    val state: StateFlow<WelcomeState> = form.asStateFlow()

    /** The text changed: it is kept as typed and the last failure is dropped. */
    fun urlChanged(url: String) {
        if (form.value.connecting) return
        form.update { it.copy(url = url, failure = null) }
    }

    /**
     * Puts back the text the screen saved, in a process that took over from the one it was typed
     * in: the app ends itself when a CA of the device changes (#924). An address that is here
     * already stays, and so does its failure.
     */
    fun restore(url: String) {
        form.update { if (it.url.isEmpty() && !it.connecting) it.copy(url = url) else it }
    }

    /** Connect: sends the text as typed, once. A second call while one runs does nothing. */
    fun connect() {
        val url = form.value.url
        val started = form.getAndUpdateConnecting()
        if (!started) return
        command {
            try {
                core.app().firstSetUp(url)
                // The shell leaves this screen once the app crate says a server is saved, so
                // the form stays busy and no second command can start.
            } catch (failure: FirstSetupException) {
                failed(failure.toWelcomeFailure())
            }
        }
    }

    override fun refused(error: ErrorCode) = failed(WelcomeFailure.Shared(error))

    private fun failed(failure: WelcomeFailure) = form.update { it.copy(connecting = false, failure = failure) }
}

/** Marks the form as connecting and answers whether this call started the Connect. */
private fun MutableStateFlow<WelcomeState>.getAndUpdateConnecting(): Boolean {
    while (true) {
        val before = value
        if (before.connecting) return false
        if (compareAndSet(before, before.copy(connecting = true, failure = null))) return true
    }
}

private fun FirstSetupException.toWelcomeFailure(): WelcomeFailure =
    when (this) {
        is FirstSetupException.InvalidUrl -> WelcomeFailure.InvalidUrl
        is FirstSetupException.Unreachable -> WelcomeFailure.Unreachable
        is FirstSetupException.NotGatunoServer -> WelcomeFailure.NotGatunoServer
        is FirstSetupException.Tls -> WelcomeFailure.Tls
        is FirstSetupException.Redirected -> WelcomeFailure.Redirected
        is FirstSetupException.RedirectedToHttps -> WelcomeFailure.RedirectedToHttps
        is FirstSetupException.ServerTooOld -> WelcomeFailure.ServerTooOld
        is FirstSetupException.AlreadySet -> WelcomeFailure.AlreadySet
        is FirstSetupException.CouldNotSave -> WelcomeFailure.CouldNotSave
        is FirstSetupException.Shared -> WelcomeFailure.Shared(code)
    }
