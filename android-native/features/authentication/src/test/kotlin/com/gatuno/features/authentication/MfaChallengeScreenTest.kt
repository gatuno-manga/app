package com.gatuno.features.authentication

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.MfaChallengeFailure
import com.gatuno.core.ffi.MfaChallengeOutcome
import com.gatuno.core.ffi.MfaChallengeState
import com.gatuno.core.ffi.MfaCodeFieldError
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.features.authentication.components.molecules.OneTimeCode
import com.gatuno.testing.fakes.idleChallenge
import com.gatuno.testing.fakes.noChallenge
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

internal const val CODE = "123456"
internal val CODE_LABEL = DesignR.string.mfa_code_label
private val VERIFY = R.string.authentication_mfa_verify_button

private val busy = MfaChallengeState(FormActivity.BUSY, null, null)

private fun failed(failure: MfaChallengeFailure) = idleChallenge().copy(outcome = MfaChallengeOutcome.Failed(failure))

private fun failed(failure: SignInFailure) = failed(MfaChallengeFailure.Other(failure))

private val verified = idleChallenge().copy(outcome = MfaChallengeOutcome.SignedIn)

/** The MFA challenge over the fake object of #411, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class MfaChallengeScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private var fixture = AuthenticationFixture(Destination.MfaChallenge(null))
    private val script get() = fixture.challenge.script

    private fun verify(answer: MfaChallengeState) {
        fixture.show(rule)
        rule.type(CODE_LABEL, CODE)
        script.answer("verify") { script.state = answer }
        rule.tap(VERIFY)
    }

    private fun selection(): TextRange =
        rule.onNode(field(CODE_LABEL)).fetchSemanticsNode().config[SemanticsProperties.TextSelectionRange]

    @Test
    fun `it shows its title as a heading and a named field that has the focus`() {
        fixture.show(rule)

        rule.onNodeWithText(stringRes(R.string.authentication_mfa_challenge_title)).assert(heading)
        rule
            .onNode(field(CODE_LABEL))
            .assertIsEnabled()
            .assertIsFocused()
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.ContentType, OneTimeCode))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.ImeAction, ImeAction.Done))
        assertEquals(0, fixture.navigator.backs)
    }

    @Test
    fun `Done sends the code as typed, once`() {
        fixture.show(rule)
        rule.type(CODE_LABEL, " 4F7A0-92CD1 ")
        script.answer("verify") { script.state = busy }
        rule.onNode(field(CODE_LABEL)).performImeAction()
        rule.waitForIdle()
        rule.onNode(button(VERIFY)).performClick()

        // The core trims it.
        assertEquals(listOf(listOf(" 4F7A0-92CD1 ")), script.commands.map { it.arguments })
    }

    @Test
    fun `while a code is verified the field waits with it and only back is left`() {
        verify(busy)

        rule.onNode(field(CODE_LABEL)).assertIsNotEnabled().assertTextContains(CODE)
        rule
            .onNode(button(VERIFY))
            .assertIsNotEnabled()
            .assert(
                SemanticsMatcher.expectValue(
                    SemanticsProperties.StateDescription,
                    stringRes(DesignR.string.common_loading),
                ),
            )
        rule.tap(R.string.authentication_auth_back)
        assertEquals(1, fixture.navigator.backs)
    }

    @Test
    fun `a wrong code is a live error of the field, and the code is selected for retyping`() {
        verify(failed(MfaChallengeFailure.WrongCode))

        val text = stringRes(R.string.authentication_mfa_error_invalid_code)
        rule
            .onNode(field(CODE_LABEL))
            .assertIsFocused()
            .assertTextContains(CODE)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, text))
        rule.onNode(hasText(text) and polite, useUnmergedTree = true).assertExists()
        assertEquals(TextRange(0, CODE.length), selection())

        rule.type(CODE_LABEL, "654321")
        assertEquals("654321", rule.drawn(CODE_LABEL))
        // The stream tells the same state again: what is typed now is not selected again.
        script.state = failed(MfaChallengeFailure.WrongCode)
        rule.waitForIdle()
        assertEquals(TextRange(6), selection())
    }

    @Test
    fun `a code that was not sent is an error of the field`() {
        fixture.show(rule)
        script.answer("verify") { script.state = idleChallenge().copy(codeError = MfaCodeFieldError.MISSING) }
        rule.tap(VERIFY)

        val text = stringRes(R.string.authentication_mfa_code_required)
        rule.onNode(field(CODE_LABEL)).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, text))
    }

    @Test
    fun `each other failure is a live message of the form and the code stays`() {
        val texts =
            mapOf(
                SignInFailure.RateLimited(null) to R.string.authentication_form_error_rate_limited,
                SignInFailure.Offline to R.string.authentication_form_error_offline,
                SignInFailure.NoAnswer to R.string.authentication_mfa_error_code_used,
                SignInFailure.Unexpected to R.string.authentication_form_error_unexpected,
                SignInFailure.NotStored to R.string.authentication_form_error_not_stored,
                SignInFailure.Rejected to R.string.authentication_mfa_error_unknown,
            )
        fixture.show(rule)
        rule.type(CODE_LABEL, CODE)
        texts.forEach { (failure, text) ->
            script.answer("verify") { script.state = failed(failure) }
            rule.tap(VERIFY)
            rule.onNode(hasText(stringRes(text)) and polite).assertExists()
        }

        rule.onNode(field(CODE_LABEL)).assertIsEnabled().assertTextContains(CODE)
        assertEquals(0, fixture.navigator.backs)
        assertTrue(fixture.navigator.signedIn.isEmpty())
    }

    @Test
    fun `after no answer the code is selected, for the server may have used it`() {
        verify(failed(SignInFailure.NoAnswer))

        assertEquals(TextRange(0, CODE.length), selection())
        // Without a tap, which would undo the selection.
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
    }

    @Test
    fun `a refusal of the core is shown and the form can be sent again`() {
        fixture.show(rule)
        script.answer("verify") { throw ErrorCode.ChangingServer() }
        rule.tap(VERIFY)

        rule.onNode(hasText(stringRes(DesignR.string.error_code_changing_server)) and polite).assertExists()
        rule.onNode(button(VERIFY)).assertIsEnabled()
    }

    @Test
    fun `a success says signed in once with no return target, and nothing more is sent`() {
        verify(verified)
        rule.onNode(button(VERIFY)).assertIsNotEnabled().performClick()
        script.state = verified.copy()
        rule.waitForIdle()

        assertEquals(listOf<ReturnTarget?>(null), fixture.navigator.signedIn)
        assertEquals(1, script.commands.size)
        assertEquals(0, fixture.navigator.backs)
        assertEquals("", rule.drawn(CODE_LABEL))
    }

    @Test
    fun `a success hands over the return target`() {
        fixture = AuthenticationFixture(Destination.MfaChallenge(ReturnTarget.Profile))
        verify(verified)

        assertEquals(listOf<ReturnTarget?>(ReturnTarget.Profile), fixture.navigator.signedIn)
    }

    @Test
    fun `an expired challenge asks for back once and says nothing`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.type(CODE_LABEL, CODE)
        script.answer("verify") { script.state = failed(MfaChallengeFailure.Expired) }
        rule.tap(VERIFY)

        assertEquals(1, fixture.navigator.backs)
        assertNoForm()
        tester.emulateSavedInstanceStateRestore()
        assertEquals(1, fixture.navigator.backs)
        assertTrue(fixture.navigator.signedIn.isEmpty())
    }

    @Test
    fun `a screen restored with no challenge asks for back once and shows no form`() {
        fixture = AuthenticationFixture(Destination.MfaChallenge(ReturnTarget.Profile))
        fixture.authentication.firstChallenge = noChallenge()
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.waitForIdle()

        assertNoForm()
        assertEquals(1, fixture.navigator.backs)
        tester.emulateSavedInstanceStateRestore()
        assertEquals(1, fixture.navigator.backs)
        assertTrue(fixture.navigator.signedIn.isEmpty())
    }

    /** Only the back arrow is left. */
    private fun assertNoForm() {
        rule.onNode(field(CODE_LABEL)).assertDoesNotExist()
        rule.onNode(button(VERIFY)).assertDoesNotExist()
        rule.onNode(button(R.string.authentication_auth_back)).assertExists()
        val live = rule.onAllNodes(isRoot().not() and polite, useUnmergedTree = true).fetchSemanticsNodes()
        assertTrue(live.isEmpty())
    }

    @Test
    fun `a rotation keeps the typed code and does not move the focus again`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { fixture.Content() }
        rule.type(CODE_LABEL, CODE)

        tester.emulateSavedInstanceStateRestore()

        rule.onNode(field(CODE_LABEL)).assertIsNotFocused().assertTextContains(CODE)
        assertEquals(1, fixture.authentication.challengeScreens.size)
    }

    @Test
    @Config(qualifiers = "pt-w640dp-h320dp-land", fontScale = 2f)
    fun `on a small landscape phone with a large font the message is scrolled to`() {
        verify(failed(SignInFailure.Offline))

        rule.onNodeWithText("Não foi possível acessar o servidor. Verifique sua conexão.").assertIsDisplayed()
    }
}
