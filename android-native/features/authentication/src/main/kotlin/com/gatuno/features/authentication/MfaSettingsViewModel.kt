package com.gatuno.features.authentication

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsFailure
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsScreen
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.core.ffi.MfaSettingsStateListener
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.MfaSettingsRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.update

/** What the page asks before it does it. */
enum class MfaQuestion {
    /** A new authenticator: it turns the second factor off at once, and needs a code for that. */
    Reconfigure,

    /** Turning it off needs a code. */
    Disable,
}

/** Whether the user says the backup codes are saved. */
enum class CodesKept { No, Yes }

/** What the page shows but for the secrets. [submit] is the number of the command it answers. */
data class MfaPage(
    val state: MfaSettingsState,
    val submit: Int = 0,
    val question: MfaQuestion? = null,
    val kept: CodesKept = CodesKept.No,
)

/**
 * The ViewModel of the MFA page (`SET-C11`). The object of #411 does the work and holds the
 * secrets; this holds the typed code, the open question and, only while the page shows them, the
 * secret and the backup codes. A rotation and a change of width keep them, and nothing saves them.
 */
@Suppress("TooManyFunctions") // one per command of the object
class MfaSettingsViewModel(
    core: Core,
    inputs: ScreenInputs<MfaSettingsRoute>,
) : ScreenViewModel<MfaSettingsRoute>(core, inputs) {
    private var submits = 0
    private var selectedFor = 0

    var code: TypedCode by mutableStateOf(TypedCode())

    /** The secret, while the page shows the set-up. */
    var secret: SetupSecret? by mutableStateOf(null)
        private set

    /** The backup codes, while the page shows them. */
    var backupCodes: BackupCodeList? by mutableStateOf(null)
        private set

    private val shown =
        MutableStateFlow(MfaPage(MfaSettingsState(MfaSettingsPhase.Loading, MfaSettingsActivity.LOADING, null, null)))

    // After the ones above: the stream starts here, and `show` uses them.
    private val screen =
        handle(
            create = { core.authentication().openMfaSettings() },
            current = { it.state() },
            updates = { screen -> screen.states().onEach { show(screen, it) } },
        )

    val page: StateFlow<MfaPage> = shown.asStateFlow()

    fun retry() = send { it.retry() }

    fun beginSetup() = send { it.beginSetup() }

    fun confirmSetup() = send { it.confirmSetup(code.text) }

    fun cancelSetup() = send { it.cancelSetup() }

    fun askToReconfigure() = ask(MfaQuestion.Reconfigure)

    /** Turns the second factor off with the code of the question and sets it up again. */
    fun reconfigure() = answer { it.reconfigure(code.text) }

    fun askToDisable() = ask(MfaQuestion.Disable)

    /** Turns the second factor off with the code of the question. */
    fun disable() = answer { it.disable(code.text) }

    /** Closes the question with nothing done. */
    fun dismiss() {
        code = TypedCode()
        shown.update { it.copy(question = null) }
    }

    fun keep(kept: CodesKept) = shown.update { it.copy(kept = kept) }

    /** The user is done with the codes: the core wipes them. It does nothing until they said so. */
    fun codesSaved() {
        if (shown.value.kept == CodesKept.Yes) send { it.codesSaved() }
    }

    /** Hands the authenticator link to [open]. It is read for this and kept nowhere. */
    fun openAuthenticator(open: (String) -> Unit) = screen.command { it.authenticatorLink()?.let(open) }

    override fun refused(error: ErrorCode) {
        // The code of a set-up stays in its field; the one of a question goes with the question.
        if (shown.value.question != null) dismiss()
        val failure = MfaSettingsFailure.Other(SignInFailure.Failed(error))
        shown.update { it.copy(state = it.state.copy(failure = failure), submit = submits) }
    }

    private fun ask(question: MfaQuestion) {
        if (shown.value.state.activity != MfaSettingsActivity.IDLE) return
        code = TypedCode()
        shown.update { it.copy(state = it.state.copy(codeError = null), question = question) }
    }

    /** Sends the code of the question. It stays open for a code that was not sent. */
    private fun answer(command: (MfaSettingsScreen) -> Unit) =
        send {
            command(it)
            if (it.state().codeError == null) dismiss()
        }

    /** Sends a command, unless one runs: the core would ignore it. */
    private fun send(command: (MfaSettingsScreen) -> Unit) {
        if (shown.value.state.activity != MfaSettingsActivity.IDLE) return
        submits++
        screen.command {
            command(it)
            // Read now, not from the stream: a second tap in the same frame finds the page busy.
            show(it, it.state())
        }
    }

    private fun show(
        screen: MfaSettingsScreen,
        state: MfaSettingsState,
    ) {
        // Before the state, so a page that shows a phase has its secret.
        secret = if (state.phase == MfaSettingsPhase.Setup) screen.setupSecret()?.let(::SetupSecret) else null
        backupCodes =
            if (state.phase == MfaSettingsPhase.BackupCodes) BackupCodeList(screen.backupCodes()) else null
        val before = shown.value
        val samePhase = before.state.phase::class == state.phase::class
        if (!samePhase) code = TypedCode()
        if (state.needsAnotherCode()) selectOnce()
        shown.value =
            MfaPage(
                state = state,
                submit = submits,
                question = before.question.takeIf { samePhase },
                kept = if (samePhase) before.kept else CodesKept.No,
            )
    }

    /** As in the challenge: once per answer. */
    private fun selectOnce() {
        if (selectedFor == submits) return
        selectedFor = submits
        code = code.selected()
    }
}

/** Whether the same code cannot work again: it is wrong, or the server may have used it. */
internal fun MfaSettingsState.needsAnotherCode(): Boolean {
    val lost = (failure as? MfaSettingsFailure.Other)?.failure == SignInFailure.NoAnswer
    return codeError != null || failure == MfaSettingsFailure.WrongCode || lost
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun MfaSettingsScreen.states(): Flow<MfaSettingsState> =
    watchFlow { sink -> subscribeState(MfaSettingsStateRelay(sink)) }

private class MfaSettingsStateRelay(
    private val sink: WatchSink<MfaSettingsState>,
) : MfaSettingsStateListener {
    override fun value(state: MfaSettingsState) = sink.value(state)

    override fun closed() = sink.closed()
}
