package com.gatuno.features.welcome

import android.text.InputType
import android.view.View
import android.view.inputmethod.EditorInfo
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.FirstSetupException
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Relaunch
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.WelcomeRoute
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeApp
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The text field: the node that holds the editable text, enabled or not. */
private val field = SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText)

/** The Connect button: the node with the role button that carries the label. */
private fun connectButton(label: String) =
    hasText(label) and SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)

/** An app whose first set-up answers what the test scripts and records the text it was given. */
private class ScriptedApp(
    private val answer: suspend () -> Unit = {},
) : FakeApp() {
    val urls = mutableListOf<String>()

    override suspend fun firstSetUp(url: String) {
        urls += url
        answer()
    }
}

private class Owner : ViewModelStoreOwner {
    override val viewModelStore = ViewModelStore()
}

/** The welcome screen over the fake core: one test per state, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class WelcomeScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private lateinit var view: View

    private val relaunches = mutableListOf<Relaunch>()

    private fun show(app: ScriptedApp) {
        val core = FakeCore().apply { this.app = app }
        rule.setContent {
            view = LocalView.current
            GatunoTheme(ThemeChoice.Light, false) {
                val controller = rememberNavController()
                NavHost(navController = controller, startDestination = WelcomeRoute) {
                    composable<WelcomeRoute> { WelcomeScreen(ScreenContext(core, relaunch = { relaunches += it })) }
                }
            }
        }
    }

    private fun connect(
        app: ScriptedApp,
        typed: String = "https://example.com/api",
    ) {
        show(app)
        if (typed.isNotEmpty()) rule.onNode(field).performTextInput(typed)
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).performClick()
        rule.waitForIdle()
    }

    private fun fails(
        failure: FirstSetupException,
        message: Int,
    ) {
        val app = ScriptedApp { throw failure }
        connect(app)
        rule.onNodeWithText(stringRes(message)).assertExists()
        assertEquals(listOf("https://example.com/api"), app.urls)
    }

    @Test
    fun `the default state shows the title as a heading, the instructions, an empty field and Connect`() {
        show(ScriptedApp())

        rule
            .onNodeWithText(stringRes(R.string.welcome_welcome_title))
            .assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading))
        rule.onNodeWithText(stringRes(R.string.welcome_welcome_instructions)).assertExists()
        rule.onNode(field).assertTextContains("", substring = false)
        rule.onNodeWithText(stringRes(R.string.welcome_url_label)).assertExists()
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).assertIsEnabled()
    }

    @Test
    fun `the typed address is there again after a restart of the app`() {
        val restoration = StateRestorationTester(rule)
        // A new owner of the ViewModels each time, as a new process has: only saved state comes back.
        var owner = Owner()
        restoration.setContent {
            CompositionLocalProvider(LocalViewModelStoreOwner provides owner) {
                GatunoTheme(ThemeChoice.Light, false) {
                    NavHost(navController = rememberNavController(), startDestination = WelcomeRoute) {
                        composable<WelcomeRoute> {
                            WelcomeScreen(ScreenContext(FakeCore().apply { app = ScriptedApp() }))
                        }
                    }
                }
            }
        }
        rule.onNode(field).performTextInput("https://example.com/api")

        owner = Owner()
        restoration.emulateSavedInstanceStateRestore()

        rule.onNode(field).assertTextContains("https://example.com/api")
    }

    @Test
    fun `an untrusted certificate offers to restart the app, and no other failure does`() {
        var failure: FirstSetupException = FirstSetupException.Unreachable()
        connect(ScriptedApp { throw failure })
        val restart = stringRes(DesignR.string.error_restart)
        rule.onNodeWithText(restart).assertDoesNotExist()

        failure = FirstSetupException.Tls()
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).performClick()
        rule.onNodeWithText(restart).performClick()

        assertEquals(listOf(Relaunch.SAME_PLACE), relaunches)
    }

    @Test
    fun `the focused field shows its hint`() {
        show(ScriptedApp())

        rule.onNode(field).performClick()
        rule.onNodeWithText(stringRes(R.string.welcome_url_hint)).assertExists()
    }

    @Test
    fun `an empty address is sent to the command as typed and shows the invalid URL message`() {
        val app = ScriptedApp { throw FirstSetupException.InvalidUrl() }
        connect(app, typed = "")

        rule.onNodeWithText(stringRes(R.string.welcome_error_invalid_url)).assertExists()
        assertEquals(listOf(""), app.urls)
    }

    @Test
    fun `the address is sent untrimmed`() {
        val app = ScriptedApp { throw FirstSetupException.InvalidUrl() }
        connect(app, typed = " example.com/ ")

        assertEquals(listOf(" example.com/ "), app.urls)
    }

    @Test
    fun `an unreachable server shows its message`() =
        fails(FirstSetupException.Unreachable(), R.string.welcome_error_unreachable)

    @Test
    fun `a server that is not Gatuno shows its message`() =
        fails(FirstSetupException.NotGatunoServer(), R.string.welcome_error_not_gatuno)

    @Test
    fun `an untrusted certificate shows its message`() = fails(FirstSetupException.Tls(), R.string.welcome_error_tls)

    @Test
    fun `a server that is too old shows its message`() =
        fails(FirstSetupException.ServerTooOld(), R.string.welcome_error_server_too_old)

    @Test
    fun `a redirect shows its message`() = fails(FirstSetupException.Redirected(), R.string.welcome_error_redirected)

    @Test
    fun `a redirect to https shows its message`() =
        fails(FirstSetupException.RedirectedToHttps(null), R.string.welcome_error_redirected_https)

    @Test
    fun `an address that could not be saved shows its message`() =
        fails(FirstSetupException.CouldNotSave(), R.string.welcome_error_could_not_save)

    @Test
    fun `a server already set shows its message`() =
        fails(FirstSetupException.AlreadySet(), R.string.welcome_error_already_set)

    @Test
    fun `a shared code of the core shows the shared message and not the code`() =
        fails(FirstSetupException.Shared(ErrorCode.Offline()), DesignR.string.error_code_offline)

    @Test
    fun `the error is the field's error and a live region`() {
        connect(ScriptedApp { throw FirstSetupException.Unreachable() })

        val message = stringRes(R.string.welcome_error_unreachable)
        rule.onNode(field).assert(SemanticsMatcher.expectValue(SemanticsProperties.Error, message))
        rule
            .onNode(
                hasText(
                    message,
                ) and SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite),
                useUnmergedTree = true,
            ).assertExists()
    }

    @Test
    fun `the typed address stays after a failure and typing clears the message`() {
        connect(ScriptedApp { throw FirstSetupException.Unreachable() })

        rule.onNode(field).assertTextContains("https://example.com/api")
        rule.onNode(field).performTextInput("x")
        rule.onNodeWithText(stringRes(R.string.welcome_error_unreachable)).assertDoesNotExist()
    }

    @Test
    fun `while connecting the field is disabled, the button is busy and keeps its name`() {
        val pending = CompletableDeferred<Unit>()
        val app = ScriptedApp { pending.await() }
        connect(app)
        rule.waitUntil { app.urls.isNotEmpty() }

        rule.onNode(field).assertIsNotEnabled()
        rule
            .onNode(connectButton(stringRes(R.string.welcome_connect_button)))
            .assertIsNotEnabled()
            .assert(
                SemanticsMatcher.expectValue(
                    SemanticsProperties.StateDescription,
                    stringRes(DesignR.string.common_loading),
                ),
            )
        pending.complete(Unit)
        rule.waitForIdle()
    }

    @Test
    fun `a success calls the command once and the screen sends nothing more`() {
        val app = ScriptedApp()
        connect(app)
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).performClick()
        rule.waitForIdle()

        assertEquals(listOf("https://example.com/api"), app.urls)
        rule.onNode(field).assertIsNotEnabled()
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).assertIsNotEnabled()
    }

    @Test
    fun `the form is enabled again after a failure`() {
        connect(ScriptedApp { throw FirstSetupException.Unreachable() })

        rule.onNode(field).assertIsEnabled()
        rule.onNode(connectButton(stringRes(R.string.welcome_connect_button))).assertIsEnabled()
    }

    @Test
    fun `another shared code shows its own shared message`() =
        fails(
            FirstSetupException.Shared(ErrorCode.Unauthorized()),
            DesignR.string.error_code_unauthorized,
        )

    @Test
    fun `the field asks for the Go action`() {
        show(ScriptedApp())

        rule.onNode(field).assert(SemanticsMatcher.expectValue(SemanticsProperties.ImeAction, ImeAction.Go))
    }

    @Test
    fun `the field asks for the URL keyboard`() {
        show(ScriptedApp())
        rule.onNode(field).performClick()

        // What the system asks of the focused view to choose the keyboard.
        val asked = EditorInfo()
        rule.runOnIdle { view.onCreateInputConnection(asked) }

        val variation = asked.inputType and (InputType.TYPE_MASK_CLASS or InputType.TYPE_MASK_VARIATION)
        assertEquals(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI, variation)
    }

    @Test
    fun `the content scrolls`() {
        show(ScriptedApp())

        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)).assertExists()
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `on a wide window the field is at most 480 dp wide minus its padding, and centred`() {
        show(ScriptedApp())

        val bounds = rule.onNode(field).getBoundsInRoot()
        assertTrue("field is ${bounds.width} wide", bounds.width <= 480.dp)
        assertEquals(500f, (bounds.left + bounds.right).value / 2, 1f)
    }
}
