package com.gatuno.features.authentication

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.MfaChallengeFailure
import com.gatuno.core.ffi.MfaChallengeOutcome
import com.gatuno.core.ffi.MfaChallengeScreen
import com.gatuno.core.ffi.MfaChallengeState
import com.gatuno.core.ffi.MfaChallengeStateListener
import com.gatuno.core.ffi.MfaCodeFieldError
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.update

/** How a challenge ended. */
enum class ChallengeEnd {
    /** The user is signed in: the authentication screens close. */
    SignedIn,

    /** There is no challenge, or it expired: the screen goes back to sign-in, which tells it (`AUTH-R3`). */
    Gone,
}

/**
 * What the challenge shows. [submit] is the number of the verify it answers. [end] stays, so the
 * form does not come back while the screen leaves; [news] is the same until the screen acted on it.
 */
data class ChallengeForm(
    val submit: Int = 0,
    val activity: FormActivity = FormActivity.IDLE,
    val codeError: MfaCodeFieldError? = null,
    val failure: MfaChallengeFailure? = null,
    val end: ChallengeEnd? = null,
    val news: ChallengeEnd? = null,
)

/**
 * The ViewModel of the MFA challenge. The object of #411 holds the pending challenge, checks a code
 * and signs in with it; this holds the typed code, bridges the state and hands the end out once.
 */
class MfaChallengeViewModel(
    core: Core,
    inputs: ScreenInputs<MfaChallengeRoute>,
) : ScreenViewModel<MfaChallengeRoute>(core, inputs) {
    private var submits = 0
    private var selectedFor = 0
    private var actedOn = false
    private val shown = MutableStateFlow(ChallengeForm())

    // After the ones above: the stream starts here, and `show` uses them.
    private val screen =
        handle(
            create = { core.authentication().openMfaChallenge() },
            current = { it.state() },
            updates = { it.states().onEach(::show) },
        )

    val form: StateFlow<ChallengeForm> = shown.asStateFlow()

    var code: TypedCode by mutableStateOf(TypedCode())

    init {
        // Now, not with the stream: with no challenge the first frame shows no form.
        show(screen.state.value)
    }

    /** Sends the code. It does nothing while one is verified and once the challenge is over. */
    fun verify() {
        val now = shown.value
        if (now.activity == FormActivity.BUSY || now.end != null) return
        submits++
        screen.command {
            it.verify(code.text)
            // Read now, not from the stream: a second tap in the same frame finds the form busy.
            show(it.state())
        }
    }

    /** The screen acted on [ChallengeForm.news]. */
    fun acted() {
        actedOn = true
        code = TypedCode()
        shown.update { it.copy(news = null) }
    }

    override fun refused(error: ErrorCode) =
        shown.update {
            ChallengeForm(submits, failure = MfaChallengeFailure.Other(SignInFailure.Failed(error)))
        }

    private fun show(state: MfaChallengeState) {
        val failure = (state.outcome as? MfaChallengeOutcome.Failed)?.failure
        val end = state.outcome?.end()
        if (state.codeError != null || failure?.needsAnotherCode() == true) selectOnce()
        shown.value =
            ChallengeForm(
                submit = submits,
                activity = if (end != null) FormActivity.BUSY else state.activity,
                codeError = state.codeError,
                failure = failure,
                end = end,
                news = end.takeUnless { actedOn },
            )
    }

    /** Selects the code once per answer: the stream says the same again, and the user may be typing by then. */
    private fun selectOnce() {
        if (selectedFor == submits) return
        selectedFor = submits
        code = code.selected()
    }
}

private fun MfaChallengeOutcome.end(): ChallengeEnd? =
    when (this) {
        MfaChallengeOutcome.SignedIn -> ChallengeEnd.SignedIn
        is MfaChallengeOutcome.Failed ->
            ChallengeEnd.Gone.takeIf {
                failure == MfaChallengeFailure.NoChallenge || failure == MfaChallengeFailure.Expired
            }
    }

/** Whether the same code cannot work again: it is wrong, or the server may have used it. */
internal fun MfaChallengeFailure.needsAnotherCode(): Boolean =
    this == MfaChallengeFailure.WrongCode ||
        (this is MfaChallengeFailure.Other && failure == SignInFailure.NoAnswer)

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun MfaChallengeScreen.states(): Flow<MfaChallengeState> =
    watchFlow { sink -> subscribeState(MfaChallengeStateRelay(sink)) }

private class MfaChallengeStateRelay(
    private val sink: WatchSink<MfaChallengeState>,
) : MfaChallengeStateListener {
    override fun value(state: MfaChallengeState) = sink.value(state)

    override fun closed() = sink.closed()
}
