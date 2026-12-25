package com.gatuno.features.authentication

import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.EmailFieldError
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.PasswordFieldError
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignInNotice
import com.gatuno.core.ffi.SignInOutcome
import com.gatuno.core.ffi.SignInState
import com.gatuno.features.authentication.components.organisms.KnownEmail
import com.gatuno.testing.fakes.idleSignIn
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val EMAIL_LABEL = R.string.authentication_auth_email_label
private val PASSWORD_LABEL = R.string.authentication_auth_password_label
private val SUBMIT = R.string.authentication_auth_sign_in_button
private val LINK = R.string.authentication_auth_do_not_have_account

private val busy = SignInState(FormActivity.BUSY, null, null, null)

private fun ended(outcome: SignInOutcome) = idleSignIn().copy(outcome = outcome)

/** The sign-in screen over the fake object of #406, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class SignInScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private var fixture = AuthenticationFixture(Destination.SignIn(null))
    private val script get() = fixture.signIn.script

    /** Shows the screen and sends the form; the object answers [answer] at once. */
    private fun submit(answer: SignInState) {
        fixture.show(rule)
        rule.type(EMAIL_LABEL, EMAIL)
        rule.type(PASSWORD_LABEL, SECRET)
        script.answer("submit") { script.state = answer }
        rule.tap(SUBMIT)
    }

    private fun answer(state: SignInState) {
        script.state = state
        rule.waitForIdle()
    }

    private fun assertMessage(text: String) =
        rule
            .onNode(
                hasText(text) and
                    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite),
            ).assertExists()

    @Test
    fun `it shows the title as a heading, the named fields, the submit button and the link`() {
        fixture.show(rule)

        rule
            .onNodeWithText(stringRes(R.string.authentication_auth_sign_in_title))
            .assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading))
        rule.onNode(field(EMAIL_LABEL)).assertIsEnabled()
        rule.onNode(field(PASSWORD_LABEL)).assertIsEnabled()
        rule.onNode(button(SUBMIT)).assertIsEnabled()
        rule.onNode(button(LINK)).assertIsEnabled()
    }

    @Test
    fun `the fields carry the autofill hints of a sign-in`() {
        fixture.show(rule)

        rule
            .onNode(field(EMAIL_LABEL))
            .assert(
                SemanticsMatcher.expectValue(SemanticsProperties.ContentType, KnownEmail),
            )
        rule
            .onNode(field(PASSWORD_LABEL))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.ContentType, ContentType.Password))
    }

    @Test
    fun `the typed values are sent once as typed`() {
        submit(busy)
        rule.onNode(button(SUBMIT)).performClick()

        assertEquals(listOf(listOf(EMAIL, SECRET)), script.commands.map { it.arguments })
    }

    @Test
    fun `the keyboard goes on to the password and submits from it`() {
        fixture.show(rule)
        rule.type(EMAIL_LABEL, EMAIL)
        rule
            .onNode(field(EMAIL_LABEL))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.ImeAction, ImeAction.Next))
            .performImeAction()
        rule.onNode(field(PASSWORD_LABEL)).assertIsFocused()
        rule.type(PASSWORD_LABEL, SECRET)
        rule.onNode(field(PASSWORD_LABEL)).performImeAction()
        rule.waitForIdle()

        assertEquals(listOf(listOf(EMAIL, SECRET)), script.commands.map { it.arguments })
    }

    @Test
    fun `while a submit runs the fields are disabled and the button is busy with its name`() {
        submit(busy)

        rule.onNode(field(EMAIL_LABEL)).assertIsNotEnabled()
        rule.onNode(field(PASSWORD_LABEL)).assertIsNotEnabled()
        rule
            .onNode(button(SUBMIT))
            .assertIsNotEnabled()
            .assert(
                SemanticsMatcher.expectValue(
                    SemanticsProperties.StateDescription,
                    stringRes(DesignR.string.common_loading),
                ),
            )
        rule.onNode(button(LINK)).assertIsNotEnabled()
        rule.onNode(button(R.string.authentication_auth_back)).assertIsEnabled()
    }

    @Test
    fun `a masked password is not in the text the fields draw, also while a submit runs`() {
        submit(busy)

        val texts =
            rule.onAllNodes(isRoot().not(), useUnmergedTree = true).fetchSemanticsNodes().flatMap { node ->
                node.config.getOrNull(SemanticsProperties.Text).orEmpty() +
                    listOfNotNull(node.config.getOrNull(SemanticsProperties.EditableText))
            }
        assertTrue(texts.any { it.text == EMAIL })
        assertTrue(texts.none { SECRET in it.text })
    }

    @Test
    fun `a revealed password is masked again while a submit runs`() {
        fixture.show(rule)
        rule.type(PASSWORD_LABEL, SECRET)
        rule.tap(DesignR.string.common_show_password)
        assertEquals(SECRET, rule.drawn(PASSWORD_LABEL))

        script.answer("submit") { script.state = busy }
        rule.tap(SUBMIT)

        assertEquals("\u2022".repeat(SECRET.length), rule.drawn(PASSWORD_LABEL))
    }

    @Test
    fun `a field error is the error of its field and a live region, and the input stays`() {
        submit(idleSignIn().copy(emailError = EmailFieldError.MALFORMED, passwordError = PasswordFieldError.TOO_SHORT))

        val email = stringRes(R.string.authentication_auth_email_invalid)
        val password = stringRes(R.string.authentication_auth_password_too_short)
        rule
            .onNode(field(EMAIL_LABEL))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, email))
            .assertTextContains(EMAIL)
        rule
            .onNode(field(PASSWORD_LABEL))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, password))
        rule
            .onNode(
                hasText(email) and
                    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite),
                useUnmergedTree = true,
            ).assertExists()
        rule.onNode(button(SUBMIT)).assertIsEnabled()
    }

    @Test
    fun `a failure is a live region and the form keeps what was typed`() {
        submit(ended(SignInOutcome.Failed(SignInFailure.InvalidCredentials)))

        assertMessage(stringRes(R.string.authentication_form_error_invalid_credentials))
        rule.onNode(field(EMAIL_LABEL)).assertIsEnabled().assertTextContains(EMAIL)
        rule.tap(SUBMIT)
        assertEquals(List(2) { listOf(EMAIL, SECRET) }, script.commands.map { it.arguments })
        assertTrue(fixture.navigator.signedIn.isEmpty() && fixture.navigator.opened.isEmpty())
    }

    @Test
    fun `the message goes away when the form is sent again`() {
        submit(ended(SignInOutcome.Failed(SignInFailure.Offline)))
        script.answer("submit") { script.state = busy }
        rule.tap(SUBMIT)

        rule.onNodeWithText(stringRes(R.string.authentication_form_error_offline)).assertDoesNotExist()
    }

    @Test
    fun `a refusal of the core is shown with its shared text`() {
        fixture.show(rule)
        script.answer("submit") { throw ErrorCode.ChangingServer() }
        rule.tap(SUBMIT)

        assertMessage(stringRes(DesignR.string.error_code_changing_server))
        rule.onNode(button(SUBMIT)).assertIsEnabled()
    }

    @Test
    fun `a success says signed in once with no return target, and the form stays busy`() {
        submit(ended(SignInOutcome.SignedIn))
        rule.onNode(button(SUBMIT)).assertIsNotEnabled().performClick()
        rule.waitForIdle()

        assertEquals(listOf<ReturnTarget?>(null), fixture.navigator.signedIn)
        assertEquals(1, script.commands.size)
        assertTrue(fixture.navigator.opened.isEmpty())
    }

    @Test
    fun `a success hands over the return target`() {
        fixture = AuthenticationFixture(Destination.SignIn(ReturnTarget.RequestsList))
        submit(ended(SignInOutcome.SignedIn))

        assertEquals(listOf<ReturnTarget?>(ReturnTarget.RequestsList), fixture.navigator.signedIn)
    }

    @Test
    fun `an MFA answer opens the challenge with the return target, once per submit`() {
        fixture = AuthenticationFixture(Destination.SignIn(ReturnTarget.Profile))
        submit(ended(SignInOutcome.MfaRequired))
        val challenge = Destination.MfaChallenge(ReturnTarget.Profile)

        assertEquals(listOf<Destination>(challenge), fixture.navigator.opened)
        // Back from the challenge: the same answer to a second submit opens it again.
        rule.onNode(button(SUBMIT)).assertIsEnabled()
        rule.tap(SUBMIT)
        assertEquals(listOf<Destination>(challenge, challenge), fixture.navigator.opened)
        assertTrue(fixture.navigator.signedIn.isEmpty())
    }

    @Test
    fun `the link opens sign-up with the return target and the arrow asks for back`() {
        fixture = AuthenticationFixture(Destination.SignIn(ReturnTarget.RequestForm))
        fixture.show(rule)
        rule.tap(LINK)
        rule.tap(R.string.authentication_auth_back)

        assertEquals(listOf<Destination>(Destination.SignUp(ReturnTarget.RequestForm)), fixture.navigator.opened)
        assertEquals(1, fixture.navigator.backs)
    }

    @Test
    fun `a tap on the link during a request does nothing, so the answer finds the screen`() {
        submit(busy)
        rule.tap(LINK)
        assertTrue(fixture.navigator.opened.isEmpty())

        answer(ended(SignInOutcome.MfaRequired))

        assertEquals(listOf<Destination>(Destination.MfaChallenge(null)), fixture.navigator.opened)
        rule.onNode(button(LINK)).assertIsEnabled()
    }

    @Test
    fun `the password is dropped once the server accepted it`() {
        submit(ended(SignInOutcome.MfaRequired))

        assertEquals("", rule.drawn(PASSWORD_LABEL))
        rule.onNode(field(EMAIL_LABEL)).assertTextContains(EMAIL)
    }

    @Test
    fun `the first field with an error takes the focus, once per submit`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        val missing =
            idleSignIn().copy(
                emailError = EmailFieldError.MISSING,
                passwordError = PasswordFieldError.MISSING,
            )
        script.answer("submit") { script.state = missing }
        rule.tap(SUBMIT)
        rule.onNode(field(EMAIL_LABEL)).assertIsFocused()

        tester.emulateSavedInstanceStateRestore()
        rule.onNode(field(EMAIL_LABEL)).assertIsNotFocused()
        rule.tap(SUBMIT)
        rule.onNode(field(EMAIL_LABEL)).assertIsFocused()
    }

    @Test
    fun `a rotation during the request keeps the form and signs in once`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.type(EMAIL_LABEL, EMAIL)
        rule.type(PASSWORD_LABEL, SECRET)
        script.answer("submit") { script.state = busy }
        rule.tap(SUBMIT)

        tester.emulateSavedInstanceStateRestore()
        rule.onNode(field(EMAIL_LABEL)).assertIsNotEnabled().assertTextContains(EMAIL)
        answer(ended(SignInOutcome.SignedIn))
        tester.emulateSavedInstanceStateRestore()

        assertEquals(1, fixture.authentication.signInScreens.size)
        assertEquals(listOf<ReturnTarget?>(null), fixture.navigator.signedIn)
    }

    @Test
    fun `a rotation keeps the typed password`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.type(PASSWORD_LABEL, SECRET)

        tester.emulateSavedInstanceStateRestore()
        rule.tap(SUBMIT)

        assertEquals(listOf("", SECRET), script.commands.single().arguments)
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `on a wide window the fields are the form column less its padding`() {
        fixture.show(rule)

        assertEquals(
            432.dp,
            rule
                .onNode(field(EMAIL_LABEL))
                .getBoundsInRoot()
                .width,
        )
    }

    @Test
    @Config(qualifiers = "w640dp-h320dp-land", fontScale = 2f)
    fun `on a small landscape phone with a large font the first problem is scrolled to`() {
        submit(idleSignIn().copy(emailError = EmailFieldError.MISSING))
        rule.onNode(field(EMAIL_LABEL)).assertIsDisplayed()

        script.answer("submit") {
            script.state = ended(SignInOutcome.Failed(SignInFailure.InvalidCredentials))
        }
        rule.onNode(field(PASSWORD_LABEL)).performImeAction()
        rule.waitForIdle()
        rule.onNodeWithText(stringRes(R.string.authentication_form_error_invalid_credentials)).assertIsDisplayed()
    }

    private val expired get() = stringRes(R.string.authentication_mfa_error_challenge_expired)

    @Test
    fun `the notice of an expired challenge shows once, as a live region over the form`() {
        fixture.authentication.nextNotice = SignInNotice.CHALLENGE_EXPIRED
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.waitForIdle()

        val notice = rule.onNodeWithText(expired).assertIsDisplayed()
        notice.assert(polite.or(hasAnyAncestor(polite)))
        rule.onNode(button(SUBMIT)).assertIsEnabled()
        tester.emulateSavedInstanceStateRestore()
        rule.onNodeWithText(expired).assertDoesNotExist()
    }

    @Test
    fun `with no notice the sign-in says nothing`() {
        fixture.show(rule)

        rule.onNodeWithText(expired).assertDoesNotExist()
    }
}
