package com.gatuno.features.authentication

import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalAutofillManager
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.lifecycle.Lifecycle
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.FormActivity
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.core.ffi.SignInOutcome
import com.gatuno.core.ffi.SignUpOutcome
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.testing.fakes.idleSignIn
import com.gatuno.testing.fakes.idleSignUp
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The password manager is asked to save what the server accepted or may have, and nothing else (`AUTH-C7`). */
@RunWith(RobolectricTestRunner::class)
class AutofillTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val autofill = RecordingAutofill()
    private val fixture = AuthenticationFixture(Destination.SignIn(null))
    private lateinit var controller: NavHostController

    /** Shows home, then the screen at [route] above it. */
    private fun show(route: Any) {
        rule.setContent {
            CompositionLocalProvider(LocalAutofillManager provides autofill) {
                GatunoTheme(ThemeChoice.Light, false) {
                    controller = rememberNavController()
                    val context = ScreenContext(fixture.core, navigator = fixture.navigator)
                    NavHost(controller, startDestination = HomeRoute) {
                        composable<HomeRoute> {}
                        composable<SignInRoute> { SignInScreen(context, returnTo = null) }
                        composable<SignUpRoute> { SignUpScreen(context, returnTo = null) }
                    }
                }
            }
        }
        rule.runOnIdle { controller.navigate(route) }
        rule.waitForIdle()
    }

    private fun signIn(
        outcome: SignInOutcome,
        activity: FormActivity = FormActivity.IDLE,
    ) {
        show(SignInRoute())
        val script = fixture.signIn.script
        val answer = idleSignIn().copy(outcome = outcome.takeIf { activity == FormActivity.IDLE }, activity = activity)
        script.answer("submit") { script.state = answer }
        rule.tap(R.string.authentication_auth_sign_in_button)
    }

    private fun leave() {
        rule.runOnIdle { controller.popBackStack() }
        rule.waitForIdle()
    }

    @Test
    fun `a success saves once, and leaving after it cancels nothing`() {
        signIn(SignInOutcome.SignedIn)
        leave()

        assertEquals(listOf("commit"), autofill.asked)
    }

    @Test
    fun `a sign-in that needs a second factor is saved too`() {
        signIn(SignInOutcome.MfaRequired)

        assertEquals(listOf("commit"), autofill.asked)
    }

    @Test
    fun `a sign-up that needs a second factor is saved too`() {
        show(SignUpRoute())
        val script = fixture.signUp.script
        script.answer("submit") { script.state = idleSignUp().copy(outcome = SignUpOutcome.MfaRequired) }
        rule.tap(R.string.authentication_auth_create_account_button)

        assertEquals(listOf("commit"), autofill.asked)
    }

    @Test
    fun `an account whose sign-in failed is saved too`() {
        show(SignUpRoute())
        val script = fixture.signUp.script
        script.answer("submit") {
            script.state = idleSignUp().copy(outcome = SignUpOutcome.AccountCreated(SignInFailure.Offline))
        }
        rule.tap(R.string.authentication_auth_create_account_button)

        assertEquals(listOf("commit"), autofill.asked)
    }

    private fun unconfirmedSignUp() {
        show(SignUpRoute())
        val script = fixture.signUp.script
        script.answer("submit") { script.state = idleSignUp().copy(outcome = SignUpOutcome.Unconfirmed) }
        rule.type(R.string.authentication_auth_password_label, SECRET)
        rule.type(R.string.authentication_auth_confirm_password_label, SECRET)
        rule.tap(R.string.authentication_auth_create_account_button)
        assertEquals(emptyList<String>(), autofill.asked)
    }

    @Test
    fun `an account that may exist is saved on the way to sign-in, once, and its passwords go`() {
        fixture.navigator.onOpen = {
            // The save comes before the fields go.
            assertEquals("commit", autofill.asked.last())
            controller.navigate(SignInRoute())
        }
        unconfirmedSignUp()

        rule.tap(R.string.authentication_auth_sign_in_button)
        assertEquals(listOf("commit"), autofill.asked)
        assertEquals(listOf<Destination>(Destination.SignIn(null)), fixture.navigator.opened)

        leave()
        assertEquals("", rule.drawn(R.string.authentication_auth_password_label))
        assertEquals("", rule.drawn(R.string.authentication_auth_confirm_password_label))
        // Nothing was sent since, so there is nothing more to save.
        fixture.navigator.onOpen = {}
        rule.tap(R.string.authentication_auth_sign_in_button)
        assertEquals(1, autofill.asked.count { it == "commit" })
        assertEquals(2, fixture.navigator.opened.size)
    }

    @Test
    fun `Back from an account that may exist saves nothing`() {
        unconfirmedSignUp()

        leave()

        assertEquals(listOf("cancel"), autofill.asked.distinct())
    }

    @Test
    fun `sending an account that may exist again saves nothing and keeps the passwords`() {
        unconfirmedSignUp()

        rule.tap(R.string.authentication_auth_create_account_button)

        assertEquals(emptyList<String>(), autofill.asked)
        val sent =
            fixture.signUp.script.commands
                .map { it.arguments }
        assertEquals(List(2) { listOf("", SECRET, SECRET) }, sent)
    }

    @Test
    fun `a failure saves nothing, and leaving after it cancels the session`() {
        signIn(SignInOutcome.Failed(SignInFailure.InvalidCredentials))
        assertEquals(emptyList<String>(), autofill.asked)

        leave()

        assertEquals(listOf("cancel"), autofill.asked.distinct())
    }

    @Test
    fun `opening the other screen after a failure cancels the session`() {
        signIn(SignInOutcome.Failed(SignInFailure.InvalidCredentials))
        rule.runOnIdle { controller.navigate(SignUpRoute()) }
        rule.waitForIdle()

        assertEquals(listOf("cancel"), autofill.asked.distinct())
    }

    @Test
    fun `a success above other authentication screens closes them all`() {
        show(SignInRoute())
        rule.runOnIdle { controller.navigate(SignUpRoute()) }
        rule.waitForIdle()
        rule.runOnIdle { controller.navigate(SignInRoute()) }
        rule.waitForIdle()
        val script = fixture.signIn.script
        script.answer("submit") { script.state = idleSignIn().copy(outcome = SignInOutcome.SignedIn) }
        fixture.navigator.onSignedIn = { repeat(3) { controller.popBackStack() } }
        rule.tap(R.string.authentication_auth_sign_in_button)

        assertEquals(1, fixture.navigator.signedIn.size)
        val screens = fixture.authentication.signInScreens.map { it.script } + fixture.signUp.script
        assertEquals(listOf(1, 1, 1), screens.map { it.closeCount })
    }

    @Test
    fun `another app in front keeps the session, and the end of the Activity behind it cancels it`() {
        signIn(SignInOutcome.Failed(SignInFailure.InvalidCredentials))
        rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        assertEquals(emptyList<String>(), autofill.asked)

        rule.activityRule.scenario.moveToState(Lifecycle.State.DESTROYED)

        assertEquals(listOf("cancel"), autofill.asked.distinct())
    }

    @Test
    fun `Back during a request closes the object, and a late answer does nothing`() {
        signIn(SignInOutcome.SignedIn, FormActivity.BUSY)
        val script = fixture.signIn.script

        leave()
        script.state = idleSignIn().copy(outcome = SignInOutcome.SignedIn)
        rule.waitForIdle()

        assertEquals(1, script.closeCount)
        assertEquals(0, script.subscriptionCount)
        assertTrue(fixture.navigator.signedIn.isEmpty())
        assertEquals(listOf("cancel"), autofill.asked.distinct())
    }

    @Test
    fun `back from the challenge the sign-up says the account exists`() {
        show(SignUpRoute())
        val script = fixture.signUp.script
        script.answer("submit") { script.state = idleSignUp().copy(outcome = SignUpOutcome.MfaRequired) }
        fixture.navigator.onOpen = { controller.navigate(HomeRoute) }
        rule.tap(R.string.authentication_auth_create_account_button)

        leave()

        rule.onNodeWithText(stringRes(R.string.authentication_form_account_created)).assertExists()
        assertEquals(1, script.commands.size)
    }
}
