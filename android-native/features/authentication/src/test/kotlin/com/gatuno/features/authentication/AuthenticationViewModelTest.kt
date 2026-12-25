package com.gatuno.features.authentication

import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignInOutcome
import com.gatuno.core.ffi.SignInState
import com.gatuno.core.ffi.SignUpOutcome
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.idleSignIn
import com.gatuno.testing.fakes.idleSignUp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

private val busy = SignInState(FormActivity.BUSY, null, null, null)

@RunWith(RobolectricTestRunner::class)
class AuthenticationViewModelTest {
    private val fixture = AuthenticationFixture(Destination.SignIn(null))

    private fun signIn() =
        SignInViewModel(fixture.core, screenInputsOf(SignInRoute())).also { ShadowLooper.idleMainLooper() }

    private fun signUp() =
        SignUpViewModel(fixture.core, screenInputsOf(SignUpRoute())).also { ShadowLooper.idleMainLooper() }

    @Test
    fun `two submits in one frame send one`() {
        val model = signIn()
        val script = fixture.signIn.script
        script.answer("submit") { script.state = busy }

        model.submit(EMAIL)
        model.submit(EMAIL)

        assertEquals(1, script.commands.size)
    }

    @Test
    fun `an acceptance is news until it is acted on, and again after the next submit`() {
        val model = signIn()
        val script = fixture.signIn.script
        val mfa = idleSignIn().copy(outcome = SignInOutcome.MfaRequired)
        script.answer("submit") { script.state = mfa }

        model.submit(EMAIL)
        assertEquals(Accepted(1, Acceptance.MfaRequired), model.form.value.accepted)
        model.acted()
        // The stream says the same state again, as it does to a late subscriber.
        script.state = mfa.copy()
        ShadowLooper.idleMainLooper()
        assertNull(model.form.value.accepted)

        model.submit(EMAIL)
        ShadowLooper.idleMainLooper()
        assertEquals(Accepted(2, Acceptance.MfaRequired), model.form.value.accepted)
    }

    @Test
    fun `an account that exists is not signed up again`() {
        val model = signUp()
        val script = fixture.signUp.script
        script.answer("submit") {
            script.state = idleSignUp().copy(outcome = SignUpOutcome.AccountCreated(SignInFailure.Offline))
        }

        model.submit(EMAIL)
        ShadowLooper.idleMainLooper()
        model.submit(EMAIL)

        assertEquals(1, script.commands.size)
        assertEquals(AccountStage.Created, model.form.value.account)
    }

    @Test
    fun `both close their object when the entry leaves the back stack, also during a request`() {
        val signIn = signIn()
        val script = fixture.signIn.script
        script.answer("submit") { script.state = busy }
        signIn.submit(EMAIL)
        assertClosesItsHandles(signIn, script)
        signIn.submit(EMAIL)
        assertEquals(1, script.commands.size)

        assertClosesItsHandles(signUp(), fixture.signUp.script)
    }

    @Test
    fun `a password is not printed`() {
        val model = signIn()
        model.password = Password(SECRET)

        assertFalse(SECRET in listOf(model.password, Password(SECRET), model.form.value, model).toString())
    }
}
