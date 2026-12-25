package com.gatuno.features.authentication

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.gatuno.core.ffi.ConfirmationFieldError
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.EmailFieldError
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.NewPasswordFieldError
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignUpOutcome
import com.gatuno.core.ffi.SignUpScreen
import com.gatuno.core.ffi.SignUpState
import com.gatuno.core.ffi.SignUpStateListener
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.update

/** Whether the account of a sign-up exists. */
enum class AccountStage {
    /** No account is known to have been created. */
    None,

    /** No answer came to the creation, so it may exist or not: the way on is to try to sign in first. */
    Unconfirmed,

    /** It exists and its second factor is asked for: the challenge is opening above the screen. */
    Challenged,

    /** It exists and nobody is signed in to it: another sign-up would be refused, so the way on is sign-in. */
    Created,
}

/** What the sign-up form shows; see [SignInForm]. */
data class SignUpForm(
    val submit: Int = 0,
    val activity: FormActivity = FormActivity.IDLE,
    val emailError: EmailFieldError? = null,
    val passwordError: NewPasswordFieldError? = null,
    val confirmationError: ConfirmationFieldError? = null,
    val failure: SignInFailure? = null,
    val account: AccountStage = AccountStage.None,
    val accepted: Accepted? = null,
)

/** The ViewModel of the sign-up screen; see [SignInViewModel]. */
class SignUpViewModel(
    core: Core,
    inputs: ScreenInputs<SignUpRoute>,
) : ScreenViewModel<SignUpRoute>(core, inputs) {
    private val submits = SubmitCount()
    private val shown = MutableStateFlow(SignUpForm())
    private var backFromChallenge = false

    // After the two above: the stream starts here, and `show` uses them.
    private val screen =
        handle(
            create = { core.authentication().openSignUp() },
            current = { it.state() },
            updates = { it.states().onEach(::show) },
        )

    val form: StateFlow<SignUpForm> = shown.asStateFlow()

    var password: Password by mutableStateOf(Password())
    var confirmation: Password by mutableStateOf(Password())

    /** Sends the form. It does nothing while a submit runs and once the account exists. */
    fun submit(email: String) {
        val now = shown.value
        if (now.activity == FormActivity.BUSY || now.account == AccountStage.Created) return
        submits.sent()
        screen.command {
            it.submit(email, password.text, confirmation.text)
            // Read now, not from the stream: a second tap in the same frame finds the form busy.
            show(it.state())
        }
    }

    /**
     * The user goes to sign in. True when the values of an unconfirmed sign-up are to be saved first:
     * they are then the news in [SignUpForm.accepted], whose effect opens sign-in. Once per submit.
     */
    fun savesBeforeSignIn(): Boolean {
        val mayExist = shown.value.account == AccountStage.Unconfirmed
        val news = submits.news(Acceptance.AccountMayExist.takeIf { mayExist }) ?: return false
        shown.update { it.copy(accepted = news) }
        return true
    }

    /** The screen acted on [SignUpForm.accepted]. */
    fun acted() {
        submits.acted()
        // The server has them, or the user went to sign in with them, and nothing on the screen needs them again.
        password = Password()
        confirmation = Password()
        shown.update { it.copy(accepted = null) }
    }

    /** The screen is in front again: a challenge it opened was left, so it says where the account is. */
    fun inFront() {
        val now = shown.value
        if (now.account != AccountStage.Challenged || now.accepted != null) return
        backFromChallenge = true
        shown.value = now.copy(activity = FormActivity.IDLE, account = AccountStage.Created)
    }

    override fun refused(error: ErrorCode) =
        shown.update { SignUpForm(submit = submits.last, failure = SignInFailure.Failed(error)) }

    private fun show(state: SignUpState) {
        val outcome = state.outcome
        val account = outcome.accountStage()
        // Busy until the screen is left, so nothing is said or tapped while it goes.
        val leaving = outcome == SignUpOutcome.SignedIn || account == AccountStage.Challenged
        shown.value =
            SignUpForm(
                submit = submits.last,
                activity = if (leaving) FormActivity.BUSY else state.activity,
                emailError = state.emailError,
                passwordError = state.passwordError,
                confirmationError = state.confirmationError,
                failure = outcome?.failure(),
                account = account,
                accepted = submits.news(outcome?.acceptance()),
            )
    }

    private fun SignUpOutcome?.accountStage(): AccountStage =
        when (this) {
            is SignUpOutcome.AccountCreated -> AccountStage.Created
            SignUpOutcome.MfaRequired -> if (backFromChallenge) AccountStage.Created else AccountStage.Challenged
            SignUpOutcome.Unconfirmed -> AccountStage.Unconfirmed
            is SignUpOutcome.Failed, SignUpOutcome.SignedIn, null -> AccountStage.None
        }
}

private fun SignUpOutcome.acceptance(): Acceptance? =
    when (this) {
        SignUpOutcome.SignedIn -> Acceptance.SignedIn
        SignUpOutcome.MfaRequired -> Acceptance.MfaRequired
        is SignUpOutcome.AccountCreated -> Acceptance.AccountCreated
        is SignUpOutcome.Failed, SignUpOutcome.Unconfirmed -> null
    }

private fun SignUpOutcome.failure(): SignInFailure? =
    when (this) {
        is SignUpOutcome.Failed -> failure
        is SignUpOutcome.AccountCreated -> failure
        SignUpOutcome.SignedIn, SignUpOutcome.MfaRequired, SignUpOutcome.Unconfirmed -> null
    }

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun SignUpScreen.states(): Flow<SignUpState> = watchFlow { sink -> subscribeState(SignUpStateRelay(sink)) }

private class SignUpStateRelay(
    private val sink: WatchSink<SignUpState>,
) : SignUpStateListener {
    override fun value(state: SignUpState) = sink.value(state)

    override fun closed() = sink.closed()
}
