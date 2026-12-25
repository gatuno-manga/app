package com.gatuno.testing.fakes

import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.NoHandle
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

/**
 * A [SignInScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#407). A
 * `submit` is noted in `script.commands` and changes nothing, unless the test scripts it with
 * `script.answer("submit") { ... }`.
 */
open class FakeSignInScreen : SignInScreen(NoHandle) {
    val script = FakeScreenObject(idleSignIn())

    override fun state(): SignInState = script.state

    override fun subscribeState(listener: SignInStateListener): Subscription =
        script.subscribe(listener::value, listener::closed)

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

/** An `Authentication` that answers a new fake screen for each call, kept in order. */
open class FakeAuthenticationObject : FakeAuthentication() {
    private val signIns = mutableListOf<FakeSignInScreen>()
    private val signUps = mutableListOf<FakeSignUpScreen>()

    val signInScreens: List<FakeSignInScreen> get() = synchronized(this) { signIns.toList() }
    val signUpScreens: List<FakeSignUpScreen> get() = synchronized(this) { signUps.toList() }

    override fun openSignIn(): SignInScreen = synchronized(this) { FakeSignInScreen().also { signIns += it } }

    override fun openSignUp(): SignUpScreen = synchronized(this) { FakeSignUpScreen().also { signUps += it } }
}
