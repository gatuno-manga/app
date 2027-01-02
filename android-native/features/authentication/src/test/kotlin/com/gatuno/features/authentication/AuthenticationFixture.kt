package com.gatuno.features.authentication

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.ComposeContentTestRule
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextInput
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PageHolds
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.DestinationCodec
import com.gatuno.featureapi.route.MfaChallengeRoute
import com.gatuno.featureapi.route.MfaSettingsRoute
import com.gatuno.featureapi.route.SignInRoute
import com.gatuno.featureapi.route.SignUpRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeAuthenticationObject
import com.gatuno.testing.fakes.FakeMfaChallengeScreen
import com.gatuno.testing.fakes.FakeMfaSettingsScreen
import com.gatuno.testing.fakes.FakeSignInScreen
import com.gatuno.testing.fakes.FakeSignUpScreen
import com.gatuno.testing.stringRes

internal const val EMAIL = "reader@example.com"
internal const val SECRET = "Tr0ub4dor&3"

/** Notes what a screen asks of the shell. */
internal class RecordingNavigator : Navigator {
    val opened = mutableListOf<Destination>()
    val signedIn = mutableListOf<ReturnTarget?>()
    var backs = 0

    /** What the shell does on a success. */
    var onSignedIn: () -> Unit = {}
    var onOpen: () -> Unit = {}
    var onBack: () -> Unit = {}

    override fun open(destination: Destination) {
        opened += destination
        onOpen()
    }

    override fun signedIn(returnTo: ReturnTarget?) {
        signedIn += returnTo
        onSignedIn()
    }

    override fun back() {
        backs++
        onBack()
    }
}

/** The shell's side of a hold: [stop] does what a tap that would leave the page does (#866). */
internal class RecordingHolds : PageHolds {
    private val held = mutableListOf<() -> Unit>()

    override fun hold(onLeave: () -> Unit): () -> Unit {
        held += onLeave
        return { held -= onLeave }
    }

    /** Whether the page holds; if so it was told. */
    fun stop(): Boolean = held.lastOrNull()?.invoke() != null
}

/** The other apps of the device: notes what the page opens and shares. */
internal class FakeOtherApps : OtherApps {
    val opened = mutableListOf<String>()
    val shared = mutableListOf<String>()
    var hasAuthenticator = true

    override fun open(link: String): Boolean {
        opened += link
        return hasAuthenticator
    }

    override fun share(text: String) {
        shared += text
    }
}

/** An authentication screen over the fake core, in a back-stack entry of its own. */
internal class AuthenticationFixture(
    private val destination: Destination,
    private val theme: ThemeChoice = ThemeChoice.Light,
) {
    val authentication = FakeAuthenticationObject()
    val relaunches = mutableListOf<Relaunch>()
    val navigator = RecordingNavigator()
    val core = FakeCore().also { it.authentication = authentication }
    val signIn: FakeSignInScreen get() = authentication.signInScreens.last()
    val signUp: FakeSignUpScreen get() = authentication.signUpScreens.last()
    val challenge: FakeMfaChallengeScreen get() = authentication.challengeScreens.last()
    val settings: FakeMfaSettingsScreen get() = authentication.settingsScreens.last()
    val apps = FakeOtherApps()
    val holds = RecordingHolds()

    /** Where the shell draws the screen. */
    var pane: PanePlacement by mutableStateOf(PanePlacement.Page)

    /** The screen the entry answers for the destination. */
    @Composable
    fun Content() {
        val screen = checkNotNull(AuthenticationFeature().screen(destination))
        GatunoTheme(theme, false) {
            NavHost(rememberNavController(), startDestination = DestinationCodec.toRoute(destination)) {
                composable<SignInRoute> { screen(ScreenContext(core, navigator = navigator)) }
                composable<SignUpRoute> { screen(ScreenContext(core, navigator = navigator)) }
                composable<MfaChallengeRoute> { screen(ScreenContext(core, navigator = navigator)) }
                composable<MfaSettingsRoute> {
                    // Not through the entry: the test reads what the page gives to other apps.
                    val context = ScreenContext(core, navigator = navigator, pane = pane, holds = holds)
                    MfaSettingsScreen(context.copy(relaunch = { relaunches += it }), apps)
                }
            }
        }
    }

    fun show(rule: ComposeContentTestRule) {
        rule.setContent { Content() }
        rule.waitForIdle()
    }
}

/** The field with this label: the node that holds the editable text. */
internal fun field(label: Int): SemanticsMatcher =
    hasText(stringRes(label)) and SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText)

/** The button with this name, which is its text or its description. */
internal fun button(label: Int): SemanticsMatcher =
    SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button) and
        (hasText(stringRes(label)) or hasContentDescription(stringRes(label)))

internal fun ComposeContentTestRule.type(
    label: Int,
    text: String,
) = onNode(field(label)).performTextInput(text)

internal fun ComposeContentTestRule.tap(label: Int) {
    val node = onNode(button(label))
    if (hasAnyAncestor(hasScrollAction()).matches(node.fetchSemanticsNode())) node.performScrollTo()
    node.performClick()
    waitForIdle()
}

/** The text the field with this label draws, which is what an accessibility service reads. */
internal fun ComposeContentTestRule.drawn(label: Int): String =
    onNode(field(label)).fetchSemanticsNode().config[SemanticsProperties.EditableText].text

/** A node that is announced when it appears or changes. */
internal val polite: SemanticsMatcher =
    SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

internal val heading: SemanticsMatcher = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
