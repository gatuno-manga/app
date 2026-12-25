package com.gatuno.features.authentication

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.EmailFieldError
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.PasswordFieldError
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignInNotice
import com.gatuno.core.ffi.SignInOutcome
import com.gatuno.core.ffi.SignInScreen
import com.gatuno.core.ffi.SignInState
import com.gatuno.core.ffi.SignInStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.update

/**
 * What the sign-in form shows. [submit] is the number of the submit it answers. A success keeps
 * the form busy: the shell closes the screen, and no second submit can start before it does.
 */
data class SignInForm(
    val submit: Int = 0,
    val activity: FormActivity = FormActivity.IDLE,
    val emailError: EmailFieldError? = null,
    val passwordError: PasswordFieldError? = null,
    val failure: SignInFailure? = null,
    val accepted: Accepted? = null,
)

/**
 * The ViewModel of the sign-in screen. The object of #406 checks the form, sends it and says how
 * it ended; this holds the typed password, bridges the state and hands each success out once.
 */
class SignInViewModel(
    core: Core,
    inputs: ScreenInputs<SignInRoute>,
) : ScreenViewModel<SignInRoute>(core, inputs) {
    private val submits = SubmitCount()
    private val shown = MutableStateFlow(SignInForm())

    // After the two above: the stream starts here, and `show` uses them.
    private val screen =
        handle(
            create = { core.authentication().openSignIn() },
            current = { it.state() },
            updates = { it.states().onEach(::show) },
        )

    val form: StateFlow<SignInForm> = shown.asStateFlow()

    var password: Password by mutableStateOf(Password())

    /** Sends the form. It does nothing while a submit runs and after a success. */
    fun submit(email: String) {
        if (shown.value.activity == FormActivity.BUSY) return
        submits.sent()
        screen.command {
            it.submit(email, password.text)
            // Read now, not from the stream: a second tap in the same frame finds the form busy.
            show(it.state())
        }
    }

    /** The screen acted on [SignInForm.accepted]. */
    fun acted() {
        submits.acted()
        // The server has it, and nothing on the screen needs it again.
        password = Password()
        shown.update { it.copy(accepted = null) }
    }

    /**
     * Hands to [tell] what the core has to say once, if anything (`AUTH-C10`). A core that refuses
     * keeps it for later, and the form shows nothing for a question the user did not ask.
     */
    fun takeNotice(tell: (SignInNotice) -> Unit) =
        screen.command {
            try {
                it.takeNotice()?.let(tell)
            } catch (_: ErrorCode) {
                return@command
            }
        }

    override fun refused(error: ErrorCode) =
        shown.update { SignInForm(submit = submits.last, failure = SignInFailure.Failed(error)) }

    private fun show(state: SignInState) {
        val outcome = state.outcome
        shown.value =
            SignInForm(
                submit = submits.last,
                activity = if (outcome == SignInOutcome.SignedIn) FormActivity.BUSY else state.activity,
                emailError = state.emailError,
                passwordError = state.passwordError,
                failure = (outcome as? SignInOutcome.Failed)?.failure,
                accepted = submits.news(outcome?.acceptance()),
            )
    }
}

private fun SignInOutcome.acceptance(): Acceptance? =
    when (this) {
        SignInOutcome.SignedIn -> Acceptance.SignedIn
        SignInOutcome.MfaRequired -> Acceptance.MfaRequired
        is SignInOutcome.Failed -> null
    }

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun SignInScreen.states(): Flow<SignInState> = watchFlow { sink -> subscribeState(SignInStateRelay(sink)) }

private class SignInStateRelay(
    private val sink: WatchSink<SignInState>,
) : SignInStateListener {
    override fun value(state: SignInState) = sink.value(state)

    override fun closed() = sink.closed()
}
