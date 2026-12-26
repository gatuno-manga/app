package com.gatuno.testing.fakes

import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.MfaChallengeFailure
import com.gatuno.core.ffi.MfaChallengeOutcome
import com.gatuno.core.ffi.MfaChallengeScreen
import com.gatuno.core.ffi.MfaChallengeState
import com.gatuno.core.ffi.MfaChallengeStateListener
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.MfaSettingsScreen
import com.gatuno.core.ffi.MfaSettingsState
import com.gatuno.core.ffi.MfaSettingsStateListener
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.SignInNotice
import com.gatuno.core.ffi.SignInScreen
import com.gatuno.core.ffi.SignInState
import com.gatuno.core.ffi.SignInStateListener
import com.gatuno.core.ffi.SignUpScreen
import com.gatuno.core.ffi.SignUpState
import com.gatuno.core.ffi.SignUpStateListener
import com.gatuno.core.ffi.Subscription

/** The state of a sign-in form nothing was sent from. */
fun idleSignIn() = SignInState(FormActivity.IDLE, null, null, null)

/** The state of a sign-up form nothing was sent from. */
fun idleSignUp() = SignUpState(FormActivity.IDLE, null, null, null, null)

/** The state of a challenge no code was sent for. */
fun idleChallenge() = MfaChallengeState(FormActivity.IDLE, null, null)

/** The state of a challenge screen with no pending challenge, as after process death. */
fun noChallenge() = idleChallenge().copy(outcome = MfaChallengeOutcome.Failed(MfaChallengeFailure.NoChallenge))

/** The state of an MFA page at [phase], with no error. */
fun mfaSettings(
    phase: MfaSettingsPhase,
    activity: MfaSettingsActivity = MfaSettingsActivity.IDLE,
) = MfaSettingsState(phase, activity, null, null)

/**
 * A [SignInScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#407). A
 * `submit` is noted in `script.commands` and changes nothing, unless the test scripts it with
 * `script.answer("submit") { ... }`.
 */
open class FakeSignInScreen(
    notice: SignInNotice? = null,
) : SignInScreen(NoHandle) {
    val script = FakeScreenObject(idleSignIn())

    override fun state(): SignInState = script.state

    override fun subscribeState(listener: SignInStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    /** The notice the core tells once: the next `takeNotice` answers it, and the one after null. */
    var notice: SignInNotice? = notice

    override fun takeNotice(): SignInNotice? = notice.also { notice = null }

    override fun submit(
        email: String,
        password: String,
    ) = script.command<Unit>("submit", email, password)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** A [SignUpScreen] with no Rust object behind it; see [FakeSignInScreen]. */
open class FakeSignUpScreen : SignUpScreen(NoHandle) {
    val script = FakeScreenObject(idleSignUp())

    override fun state(): SignUpState = script.state

    override fun subscribeState(listener: SignUpStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun submit(
        email: String,
        password: String,
        confirmation: String,
    ) = script.command<Unit>("submit", email, password, confirmation)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/**
 * An [MfaChallengeScreen] with no Rust object behind it; see [FakeSignInScreen]. It starts at
 * [first]: with no pending challenge that is [noChallenge].
 */
open class FakeMfaChallengeScreen(
    first: MfaChallengeState = idleChallenge(),
) : MfaChallengeScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): MfaChallengeState = script.state

    override fun subscribeState(listener: MfaChallengeStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun verify(code: String) = script.command<Unit>("verify", code)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/**
 * An [MfaSettingsScreen] with no Rust object behind it; see [FakeSignInScreen]. As the Rust one, it
 * hands [secret] and [link] out only in the set-up and [codes] only in their phase.
 */
@Suppress("TooManyFunctions") // one per method of the generated class
open class FakeMfaSettingsScreen : MfaSettingsScreen(NoHandle) {
    val script = FakeScreenObject(mfaSettings(MfaSettingsPhase.Loading, MfaSettingsActivity.LOADING))
    var secret: String = "JBSWY3DPEHPK3PXP"
    var link: String = "otpauth://totp/Gatuno:reader@example.com?secret=JBSWY3DPEHPK3PXP&issuer=Gatuno"
    var codes: List<String> = listOf("4F7A0-92CD1", "09E1B-A85D7")

    override fun state(): MfaSettingsState = script.state

    override fun subscribeState(listener: MfaSettingsStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun setupSecret(): String? = secret.takeIf { script.state.phase == MfaSettingsPhase.Setup }

    override fun authenticatorLink(): String? = link.takeIf { script.state.phase == MfaSettingsPhase.Setup }

    override fun backupCodes(): List<String> =
        if (script.state.phase == MfaSettingsPhase.BackupCodes) codes else emptyList()

    override fun retry() = script.command<Unit>("retry")

    override fun beginSetup() = script.command<Unit>("beginSetup")

    override fun confirmSetup(code: String) = script.command<Unit>("confirmSetup", code)

    override fun cancelSetup() = script.command<Unit>("cancelSetup")

    override fun codesSaved() = script.command<Unit>("codesSaved")

    override fun disable(code: String) = script.command<Unit>("disable", code)

    override fun reconfigure(code: String) = script.command<Unit>("reconfigure", code)

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** An `Authentication` that answers a new fake screen for each call, kept in order. */
open class FakeAuthenticationObject : FakeAuthentication() {
    private val signIns = mutableListOf<FakeSignInScreen>()
    private val signUps = mutableListOf<FakeSignUpScreen>()

    private val challenges = mutableListOf<FakeMfaChallengeScreen>()
    private val settings = mutableListOf<FakeMfaSettingsScreen>()

    /** The first state of the challenge screens opened from now on. */
    var firstChallenge: MfaChallengeState = idleChallenge()

    /** The notice the sign-in screens opened from now on have to tell. */
    var nextNotice: SignInNotice? = null

    val signInScreens: List<FakeSignInScreen> get() = synchronized(this) { signIns.toList() }
    val signUpScreens: List<FakeSignUpScreen> get() = synchronized(this) { signUps.toList() }

    override fun openSignIn(): SignInScreen = synchronized(this) { FakeSignInScreen(nextNotice).also { signIns += it } }

    override fun openSignUp(): SignUpScreen = synchronized(this) { FakeSignUpScreen().also { signUps += it } }

    val challengeScreens: List<FakeMfaChallengeScreen> get() = synchronized(this) { challenges.toList() }
    val settingsScreens: List<FakeMfaSettingsScreen> get() = synchronized(this) { settings.toList() }

    override fun openMfaChallenge(): MfaChallengeScreen =
        synchronized(this) { FakeMfaChallengeScreen(firstChallenge).also { challenges += it } }

    override fun openMfaSettings(): MfaSettingsScreen =
        synchronized(this) { FakeMfaSettingsScreen().also { settings += it } }
}
