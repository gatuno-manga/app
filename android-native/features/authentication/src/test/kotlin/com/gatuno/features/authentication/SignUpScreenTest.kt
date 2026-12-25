package com.gatuno.features.authentication

import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performImeAction
import com.gatuno.core.ffi.ConfirmationFieldError
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.EmailFieldError
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.NewPasswordFieldError
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignUpOutcome
import com.gatuno.core.ffi.SignUpState
import com.gatuno.features.authentication.components.organisms.NewEmail
import com.gatuno.testing.fakes.idleSignUp
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private val EMAIL_LABEL = R.string.authentication_auth_email_label
private val PASSWORD_LABEL = R.string.authentication_auth_password_label
private val CONFIRM_LABEL = R.string.authentication_auth_confirm_password_label
private val SUBMIT = R.string.authentication_auth_create_account_button
private val SIGN_IN = R.string.authentication_auth_sign_in_button

private fun ended(outcome: SignUpOutcome) = idleSignUp().copy(outcome = outcome)

/** The sign-up screen over the fake object of #406, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class SignUpScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val fixture = AuthenticationFixture(Destination.SignUp(ReturnTarget.RequestsList))
    private val script get() = fixture.signUp.script

    private fun submit(answer: SignUpState) {
        fixture.show(rule)
        rule.type(EMAIL_LABEL, EMAIL)
        rule.type(PASSWORD_LABEL, SECRET)
        rule.type(CONFIRM_LABEL, SECRET)
        script.answer("submit") { script.state = answer }
        rule.tap(SUBMIT)
    }

    @Test
    fun `the three values are sent as typed and the fields wait`() {
        submit(idleSignUp().copy(activity = FormActivity.BUSY))

        assertEquals(listOf(listOf(EMAIL, SECRET, SECRET)), script.commands.map { it.arguments })
        for (label in listOf(EMAIL_LABEL, PASSWORD_LABEL, CONFIRM_LABEL)) {
            rule.onNode(field(label)).assertIsNotEnabled()
        }
        rule.onNode(button(SUBMIT)).assertIsNotEnabled()
    }

    @Test
    fun `both password fields ask for a new password`() {
        fixture.show(rule)

        val hint = SemanticsMatcher.expectValue(SemanticsProperties.ContentType, ContentType.NewPassword)
        val email = SemanticsMatcher.expectValue(SemanticsProperties.ContentType, NewEmail)
        rule.onNode(field(EMAIL_LABEL)).assert(email)
        rule.onNode(field(PASSWORD_LABEL)).assert(hint)
        rule.onNode(field(CONFIRM_LABEL)).assert(hint)
    }

    @Test
    fun `the keyboard goes through the fields and submits from the last`() {
        fixture.show(rule)
        rule.type(EMAIL_LABEL, EMAIL)
        rule.onNode(field(EMAIL_LABEL)).performImeAction()
        rule.onNode(field(PASSWORD_LABEL)).assertIsFocused().performImeAction()
        rule.onNode(field(CONFIRM_LABEL)).assertIsFocused().performImeAction()
        rule.waitForIdle()

        assertEquals(listOf(listOf(EMAIL, "", "")), script.commands.map { it.arguments })
    }

    @Test
    fun `the password rule is shown until an error takes its place`() {
        val help = stringRes(R.string.authentication_auth_password_rule)
        fixture.show(rule)
        rule.onNodeWithText(help).assertExists()

        script.state = idleSignUp().copy(passwordError = NewPasswordFieldError.NO_LOWERCASE)
        rule.waitForIdle()

        rule.onNodeWithText(help).assertDoesNotExist()
        val error = stringRes(R.string.authentication_auth_password_no_lowercase)
        rule.onNode(field(PASSWORD_LABEL)).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, error))
    }

    @Test
    fun `each field shows its own error`() {
        submit(
            idleSignUp().copy(
                emailError = EmailFieldError.MISSING,
                confirmationError = ConfirmationFieldError.MISMATCH,
            ),
        )

        val email = stringRes(R.string.authentication_auth_email_error)
        val confirmation = stringRes(R.string.authentication_auth_passwords_do_not_match)
        rule.onNode(field(EMAIL_LABEL)).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, email))
        rule.onNode(field(CONFIRM_LABEL)).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, confirmation))
        rule.onNode(field(EMAIL_LABEL)).assertTextContains(EMAIL)
    }

    @Test
    fun `a success says signed in once with the return target`() {
        submit(ended(SignUpOutcome.SignedIn))

        assertEquals(listOf<ReturnTarget?>(ReturnTarget.RequestsList), fixture.navigator.signedIn)
    }

    @Test
    fun `an MFA answer opens the challenge, and back here the way on is sign-in`() {
        submit(ended(SignUpOutcome.MfaRequired))

        assertEquals(
            listOf<Destination>(Destination.MfaChallenge(ReturnTarget.RequestsList)),
            fixture.navigator.opened,
        )
        rule.onNodeWithText(stringRes(R.string.authentication_form_account_created)).assertExists()
        rule.onNode(button(SUBMIT)).assertDoesNotExist()
    }

    @Test
    fun `an account whose sign-in failed says so and offers sign-in only`() {
        submit(ended(SignUpOutcome.AccountCreated(SignInFailure.Offline)))

        val reason = stringRes(R.string.authentication_form_error_offline)
        rule
            .onNodeWithText(stringRes(R.string.authentication_form_account_created_failed).format(reason))
            .assertExists()
        rule.onNode(button(SUBMIT)).assertDoesNotExist()
        rule.onNode(button(R.string.authentication_auth_already_have_account)).assertDoesNotExist()
        rule.onNode(field(PASSWORD_LABEL)).assertIsNotEnabled()
        assertTrue(fixture.navigator.signedIn.isEmpty() && fixture.navigator.opened.isEmpty())

        rule.tap(SIGN_IN)
        assertEquals(listOf<Destination>(Destination.SignIn(ReturnTarget.RequestsList)), fixture.navigator.opened)
        assertEquals(1, script.commands.size)
    }

    @Test
    fun `a creation with no answer says the account may exist and offers sign-in first`() {
        submit(ended(SignUpOutcome.Unconfirmed))

        val message = stringRes(R.string.authentication_form_account_unconfirmed)
        rule
            .onNode(
                hasText(message) and
                    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite),
            ).assertExists()
        assertTrue(fixture.navigator.signedIn.isEmpty() && fixture.navigator.opened.isEmpty())

        rule.tap(SIGN_IN)
        assertEquals(listOf<Destination>(Destination.SignIn(ReturnTarget.RequestsList)), fixture.navigator.opened)
        assertEquals(1, script.commands.size)
    }

    @Test
    fun `a creation with no answer can be sent again with what was typed`() {
        submit(ended(SignUpOutcome.Unconfirmed))
        rule.onNode(field(EMAIL_LABEL)).assertIsEnabled().assertTextContains(EMAIL)
        script.answer("submit") { script.state = ended(SignUpOutcome.Failed(SignInFailure.Rejected)) }
        rule.tap(SUBMIT)

        assertEquals(List(2) { listOf(EMAIL, SECRET, SECRET) }, script.commands.map { it.arguments })
        rule.onNodeWithText(stringRes(R.string.authentication_form_account_unconfirmed)).assertDoesNotExist()
        rule.onNodeWithText(stringRes(R.string.authentication_form_error_rejected)).assertExists()
    }

    @Test
    fun `back and the link leave a creation that waits`() {
        submit(idleSignUp().copy(activity = FormActivity.BUSY))
        rule.tap(R.string.authentication_auth_already_have_account)
        rule.tap(R.string.authentication_auth_back)

        assertEquals(1, fixture.navigator.opened.size)
        assertEquals(1, fixture.navigator.backs)
    }

    @Test
    fun `a failed creation can be sent again`() {
        submit(ended(SignUpOutcome.Failed(SignInFailure.Rejected)))
        rule.onNodeWithText(stringRes(R.string.authentication_form_error_rejected)).assertExists()
        rule.tap(SUBMIT)

        assertEquals(2, script.commands.size)
    }

    @Test
    fun `the link opens sign-in with the return target`() {
        fixture.show(rule)
        rule.tap(R.string.authentication_auth_already_have_account)

        assertEquals(listOf<Destination>(Destination.SignIn(ReturnTarget.RequestsList)), fixture.navigator.opened)
    }
}
