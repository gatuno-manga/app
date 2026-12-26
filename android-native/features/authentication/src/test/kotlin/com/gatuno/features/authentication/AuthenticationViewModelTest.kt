package com.gatuno.features.authentication

import androidx.compose.ui.text.input.TextFieldValue
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.MfaChallengeState
import com.gatuno.core.ffi.MfaSettingsActivity
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignInOutcome
import com.gatuno.core.ffi.SignInState
import com.gatuno.core.ffi.SignUpOutcome
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.route.MfaSettingsRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.idleSignIn
import com.gatuno.testing.fakes.idleSignUp
import com.gatuno.testing.fakes.mfaSettings
import com.gatuno.testing.fakes.noChallenge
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

    private fun challenge() =
        MfaChallengeViewModel(fixture.core, screenInputsOf(MfaChallengeRoute())).also { ShadowLooper.idleMainLooper() }

    private fun settings() =
        MfaSettingsViewModel(fixture.core, screenInputsOf(MfaSettingsRoute)).also { ShadowLooper.idleMainLooper() }

    @Test
    fun `two codes in one frame send one`() {
        val model = challenge()
        val script = fixture.challenge.script
        script.answer("verify") { script.state = MfaChallengeState(FormActivity.BUSY, null, null) }
        model.verify()
        model.verify()
        assertEquals(1, script.commands.size)

        val page = settings()
        val settings = fixture.settings.script
        settings.state = mfaSettings(MfaSettingsPhase.Setup)
        settings.answer("confirmSetup") {
            settings.state = mfaSettings(MfaSettingsPhase.Setup, MfaSettingsActivity.CONFIRMING_SETUP)
        }
        ShadowLooper.idleMainLooper()
        page.confirmSetup()
        page.confirmSetup()
        page.cancelSetup()
        assertEquals(listOf("confirmSetup"), settings.commands.map { it.name })
    }

    @Test
    fun `with no challenge the first state says so, before the stream`() {
        fixture.authentication.firstChallenge = noChallenge()
        val model = MfaChallengeViewModel(fixture.core, screenInputsOf(MfaChallengeRoute()))

        assertEquals(ChallengeEnd.Gone, model.form.value.end)
        model.verify()
        assertEquals(emptyList<Any>(), fixture.challenge.script.commands)
    }

    @Test
    fun `the MFA screens close their objects`() {
        assertClosesItsHandles(challenge(), fixture.challenge.script)
        assertClosesItsHandles(settings(), fixture.settings.script)
    }

    @Test
    fun `the secrets are held only in their phase and printed by nothing`() {
        val model = settings()
        val fake = fixture.settings
        fake.script.state = mfaSettings(MfaSettingsPhase.Setup)
        ShadowLooper.idleMainLooper()
        model.code = TypedCode(TextFieldValue("123456"))
        assertEquals(fake.secret, model.secret?.text)
        val printed = mutableListOf(model.secret, model.code, model.page.value, model).toString()

        fake.script.state = mfaSettings(MfaSettingsPhase.BackupCodes)
        ShadowLooper.idleMainLooper()
        assertNull(model.secret)
        assertEquals(fake.codes, model.backupCodes?.codes)
        val later = listOf(model.backupCodes, model.page.value).toString()
        (fake.codes + fake.secret + "123456").forEach { assertFalse(it in printed + later) }

        fake.script.state = mfaSettings(MfaSettingsPhase.Loading)
        ShadowLooper.idleMainLooper()
        assertNull(model.backupCodes)
        assertEquals("", model.code.text)
    }

    @Test
    fun `a refused disable drops the typed code, and a refused set-up keeps it`() {
        val model = settings()
        val script = fixture.settings.script
        script.state = mfaSettings(MfaSettingsPhase.Enabled(8u))
        script.answer("disable") { throw ErrorCode.ChangingServer() }
        script.answer("confirmSetup") { throw ErrorCode.ChangingServer() }
        ShadowLooper.idleMainLooper()
        model.askToDisable()
        model.code = TypedCode(TextFieldValue("4F7A0-92CD1"))
        model.disable()
        assertEquals("", model.code.text)
        assertNull(model.page.value.question)

        script.state = mfaSettings(MfaSettingsPhase.Setup)
        ShadowLooper.idleMainLooper()
        model.code = TypedCode(TextFieldValue("123456"))
        model.confirmSetup()
        assertEquals("123456", model.code.text)
    }

    @Test
    fun `a sent reconfigure drops the typed code at once, and nothing else is sent meanwhile`() {
        val model = settings()
        val script = fixture.settings.script
        script.state = mfaSettings(MfaSettingsPhase.Enabled(8u))
        script.answer("reconfigure") {
            script.state = mfaSettings(MfaSettingsPhase.Enabled(8u), MfaSettingsActivity.STARTING_SETUP)
        }
        ShadowLooper.idleMainLooper()
        model.askToReconfigure()
        model.code = TypedCode(TextFieldValue("4F7A0-92CD1"))
        model.reconfigure()
        // Before the main thread runs anything else.
        assertEquals("", model.code.text)
        assertNull(model.page.value.question)

        model.reconfigure()
        model.disable()
        model.askToReconfigure()
        ShadowLooper.idleMainLooper()
        assertEquals(listOf("reconfigure"), script.commands.map { it.name })
        assertNull(model.page.value.question)
    }

    @Test
    fun `a password is not printed`() {
        val model = signIn()
        model.password = Password(SECRET)

        assertFalse(SECRET in listOf(model.password, Password(SECRET), model.form.value, model).toString())
    }
}
