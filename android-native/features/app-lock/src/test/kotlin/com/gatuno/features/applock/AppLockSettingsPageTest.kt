package com.gatuno.features.applock

import android.view.WindowManager.LayoutParams.FLAG_SECURE
import androidx.activity.ComponentActivity
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasContentDescriptionExactly
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.AppLockChangeException
import com.gatuno.core.ffi.AppLockGrace
import com.gatuno.core.ffi.AppLockPage
import com.gatuno.core.ffi.AppLockPageState
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DeviceCredential
import com.gatuno.core.ffi.DeviceScreenLock
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LockChoices
import com.gatuno.core.ffi.LockMode
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AppLockRoute
import com.gatuno.featureapi.route.FailureRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeAppLock
import com.gatuno.testing.fakes.FakeAppLockPage
import com.gatuno.testing.fakes.FakeScreenObject.Command
import com.gatuno.testing.fakes.appLockPage
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val TITLE = R.string.app_lock_app_lock_title
private val LOCK = R.string.app_lock_app_lock_switch_title
private val FALLBACK = R.string.app_lock_app_lock_fallback_title
private val GRACE = R.string.app_lock_app_lock_grace_title
private val NOT_SAVED = R.string.app_lock_app_lock_error_save

private val switch = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch)
private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val group = SemanticsMatcher.keyIsDefined(SemanticsProperties.SelectableGroup)
private val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

private val CHOICES =
    listOf(
        R.string.app_lock_app_lock_grace_immediately,
        R.string.app_lock_app_lock_grace_thirty_seconds,
        R.string.app_lock_app_lock_grace_one_minute,
        R.string.app_lock_app_lock_grace_five_minutes,
        R.string.app_lock_app_lock_grace_fifteen_minutes,
    )

/** The app lock page over the fake object, asserted on semantics. */
@RunWith(RobolectricTestRunner::class)
class AppLockSettingsPageTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    /** Turning the lock on ends when the test says so; the others answer at once. */
    private class TurningOn : FakeAppLockPage() {
        var stored = CompletableDeferred(Unit)

        /** What the core holds, before its stream told it. */
        var ahead: AppLockPageState? = null

        override fun state(): AppLockPageState = ahead ?: super.state()

        override suspend fun setLock(mode: LockMode) {
            super.setLock(mode)
            stored.await()
        }
    }

    private val screen = TurningOn()
    private val core =
        FakeCore().apply {
            appLock =
                object : FakeAppLock() {
                    override fun openPage(): AppLockPage = screen
                }
        }
    private var backs = 0
    private var pages: NavHostController? = null
    private val navigator =
        object : Navigator by Navigator.None {
            override fun back() {
                backs++
            }
        }
    private val locked = appLockPage(LockMode.ENABLED)
    private val withoutScreenLock = DeviceScreenLock.ABSENT

    /** What the shell caps at `CREATED` while another tab is shown. The page stays composed. */
    private val tab =
        object : LifecycleOwner {
            override val lifecycle = LifecycleRegistry(this)
        }

    private fun tabMovesTo(state: Lifecycle.State) {
        rule.runOnUiThread { tab.lifecycle.currentState = state }
        rule.waitForIdle()
    }

    private fun show(
        first: AppLockPageState = appLockPage(),
        pane: PanePlacement = PanePlacement.Page,
    ) {
        screen.script.state = first
        rule.runOnUiThread { tab.lifecycle.currentState = Lifecycle.State.RESUMED }
        val page = checkNotNull(AppLockFeature().screen(Destination.AppLock))
        rule.setContent {
            val controller = rememberNavController().also { pages = it }
            GatunoTheme(ThemeChoice.Light, false) {
                CompositionLocalProvider(LocalLifecycleOwner provides tab) {
                    NavHost(controller, startDestination = AppLockRoute) {
                        composable<AppLockRoute> { page(ScreenContext(core, navigator = navigator, pane = pane)) }
                        composable<FailureRoute> { }
                    }
                }
            }
        }
        rule.waitForIdle()
    }

    private fun become(state: AppLockPageState) {
        screen.script.state = state
        rule.waitForIdle()
    }

    private fun switchOf(title: Int): SemanticsNodeInteraction = rule.onNode(switch and hasText(stringRes(title)))

    private fun choice(label: Int): SemanticsNodeInteraction {
        val named = group and hasContentDescriptionExactly(stringRes(GRACE))
        return rule.onNode(radio and hasText(stringRes(label)) and hasAnyAncestor(named))
    }

    private fun refuse(
        command: String,
        error: Exception,
    ) = screen.script.answer(command) { throw error }

    private fun expireNotice() {
        rule.mainClock.advanceTimeBy(SNACKBAR_MILLIS)
        rule.waitForIdle()
    }

    @Test
    fun `both switches show with the lock off, and no grace period`() {
        show()

        switchOf(LOCK).assertIsOff()
        switchOf(FALLBACK).assertIsOn()
        rule.onAllNodes(radio).assertCountEquals(0)
    }

    @Test
    fun `with the lock on the grace periods are one radio group with the stored one chosen`() {
        show(locked)

        switchOf(LOCK).assertIsOn()
        rule.onAllNodes(group).assertCountEquals(1)
        rule.onAllNodes(radio).assertCountEquals(CHOICES.size)
        CHOICES.forEach { choice(it).assertExists() }
        choice(R.string.app_lock_app_lock_grace_one_minute).assertIsSelected()
        rule.onNodeWithText(stringRes(GRACE)).assertDoesNotExist()
        become(appLockPage())
        rule.onAllNodes(radio).assertCountEquals(0)
    }

    @Test
    fun `a stored grace period that is not in the list chooses none`() {
        show(locked.copy(grace = null))

        rule
            .onAllNodes(radio and SemanticsMatcher.expectValue(SemanticsProperties.Selected, true))
            .assertCountEquals(0)
    }

    @Test
    fun `the texts of the switches follow the fallback`() {
        show(locked)
        switchOf(LOCK).assert(hasText(stringRes(R.string.app_lock_app_lock_switch_desc)))
        switchOf(FALLBACK).assert(hasText(stringRes(R.string.app_lock_app_lock_fallback_on_desc)))

        become(locked.copy(credential = DeviceCredential.DENIED))
        switchOf(FALLBACK).assertIsOff()
        switchOf(LOCK).assert(hasText(stringRes(R.string.app_lock_app_lock_switch_desc_biometric_only)))
        switchOf(FALLBACK).assert(hasText(stringRes(R.string.app_lock_app_lock_fallback_off_desc)))
    }

    @Test
    fun `each control sends what it asks for, and moves only with the state`() {
        show(locked)

        switchOf(LOCK).performClick()
        switchOf(FALLBACK).performClick()
        choice(R.string.app_lock_app_lock_grace_fifteen_minutes).performScrollTo().performClick()
        rule.waitForIdle()

        val sent =
            listOf(
                Command("setLock", listOf(LockMode.DISABLED)),
                Command("setDeviceCredential", listOf(DeviceCredential.DENIED)),
                Command("setGrace", listOf(AppLockGrace.FIFTEEN_MINUTES)),
            )
        assertEquals(sent, screen.script.commands)
        switchOf(LOCK).assertIsOn()
        switchOf(FALLBACK).assertIsOn()
        choice(R.string.app_lock_app_lock_grace_one_minute).assertIsSelected()
    }

    @Test
    fun `turning on sends the other value`() {
        show(appLockPage().copy(credential = DeviceCredential.DENIED))

        switchOf(LOCK).performClick()
        switchOf(FALLBACK).performClick()
        rule.waitForIdle()

        val sent =
            listOf(
                Command("setLock", listOf(LockMode.ENABLED)),
                Command("setDeviceCredential", listOf(DeviceCredential.ALLOWED)),
            )
        assertEquals(sent, screen.script.commands)
    }

    @Test
    fun `without a screen lock and with the lock off there is only the notice`() {
        show(appLockPage().copy(screenLock = withoutScreenLock))

        rule.onNode(live and hasText(stringRes(R.string.app_lock_app_lock_unsupported_desc))).assertIsDisplayed()
        rule.onAllNodes(switch).assertCountEquals(0)
        rule.onAllNodes(radio).assertCountEquals(0)
    }

    @Test
    fun `without a screen lock the lock that is on can be turned off`() {
        show(locked)
        become(locked.copy(screenLock = withoutScreenLock))

        val notice = R.string.app_lock_app_lock_unsupported_enabled_desc
        rule.onNode(live and hasText(stringRes(notice))).assertIsDisplayed()
        rule.onAllNodes(switch).assertCountEquals(1)
        rule.onAllNodes(radio).assertCountEquals(0)
        switchOf(LOCK).assertIsOn().performClick()
        assertEquals(listOf(Command("setLock", listOf(LockMode.DISABLED))), screen.script.commands)

        become(locked)
        rule.onNodeWithText(stringRes(notice)).assertDoesNotExist()
        rule.onAllNodes(switch).assertCountEquals(2)
    }

    @Test
    fun `choices that went back to their defaults are announced, and told as shown`() {
        show(locked.copy(choices = LockChoices.REPLACED))

        val notice = R.string.app_lock_page_choices_replaced
        rule.onNode(live and hasText(stringRes(notice))).assertIsDisplayed()
        assertEquals(listOf(Command("toldChoices", emptyList())), screen.script.commands)

        become(locked)
        rule.onNodeWithText(stringRes(notice)).assertDoesNotExist()
    }

    @Test
    fun `choices that go back while the page is in front are told as shown`() {
        show(locked)

        become(locked.copy(choices = LockChoices.REPLACED))

        assertEquals(listOf(Command("toldChoices", emptyList())), screen.script.commands)
    }

    /** After the reset of the cover the lock is off, and the choices are not on the page. */
    @Test
    fun `choices that the page does not show are not told until it does`() {
        show(appLockPage(choices = LockChoices.REPLACED))
        val notice = stringRes(R.string.app_lock_page_choices_replaced)
        rule.onNodeWithText(notice).assertDoesNotExist()
        become(locked.copy(choices = LockChoices.REPLACED, screenLock = withoutScreenLock))
        rule.onNodeWithText(notice).assertDoesNotExist()
        assertEquals(emptyList<Command>(), screen.script.commands)

        become(locked.copy(choices = LockChoices.REPLACED))

        rule.onNodeWithText(notice).assertIsDisplayed()
        assertEquals(listOf(Command("toldChoices", emptyList())), screen.script.commands)
    }

    @Test
    fun `a page in a hidden tab has not shown its notice to anybody`() {
        show(locked)
        tabMovesTo(Lifecycle.State.CREATED)
        screen.script.state = locked.copy(choices = LockChoices.REPLACED)
        rule.waitForIdle()
        assertFalse(screen.script.commands.any { it.name == "toldChoices" })

        tabMovesTo(Lifecycle.State.RESUMED)
        assertEquals(1, screen.script.commands.count { it.name == "toldChoices" })
    }

    @Test
    fun `with every choice kept there is no notice`() {
        show(locked)

        rule.onNodeWithText(stringRes(R.string.app_lock_page_choices_replaced)).assertDoesNotExist()
        assertEquals(emptyList<Command>(), screen.script.commands)
    }

    @Test
    fun `a failed save is said, and again when the next one fails`() {
        show(locked)
        refuse("setGrace", AppLockChangeException.NotSaved())
        val five = choice(R.string.app_lock_app_lock_grace_five_minutes)

        repeat(2) {
            five.performScrollTo().performClick()
            rule.waitForIdle()
            rule.onNodeWithText(stringRes(NOT_SAVED)).assertIsDisplayed()
            choice(R.string.app_lock_app_lock_grace_one_minute).assertIsSelected()
            expireNotice()
            rule.onNodeWithText(stringRes(NOT_SAVED)).assertDoesNotExist()
        }
    }

    @Test
    fun `a dismissed prompt and an ignored change say nothing`() {
        show()
        listOf(AppLockChangeException.Dismissed(), AppLockChangeException.Ignored()).forEach { error ->
            refuse("setLock", error)
            switchOf(LOCK).performClick()
            rule.waitForIdle()
            rule.onAllNodes(live).assertCountEquals(0)
            switchOf(LOCK).assertIsOff()
        }
    }

    @Test
    fun `a refused change says why, for the control that was tapped`() {
        show(locked)
        val fallbackEnrol = R.string.app_lock_app_lock_fallback_needs_biometric
        val lockEnrol = R.string.app_lock_app_lock_enable_needs_biometric
        val table =
            listOf(
                Triple(AppLockChangeException.NoBiometricsEnrolled(), lockEnrol, fallbackEnrol),
                Triple(AppLockChangeException.NoSensor(), lockEnrol, R.string.app_lock_app_lock_fallback_no_sensor),
                same(AppLockChangeException.LockedOut(), R.string.app_lock_app_lock_error_locked_out),
                same(AppLockChangeException.NoScreenLock(), R.string.app_lock_app_lock_error_no_credentials),
                same(AppLockChangeException.Unavailable(), R.string.app_lock_app_lock_error_unavailable),
                same(AppLockChangeException.NotProved(), R.string.app_lock_app_lock_error_failed),
                same(AppLockChangeException.Shared(ErrorCode.Transient()), NOT_SAVED),
            )
        table.forEach { (error, ofLock, ofFallback) ->
            refuse("setLock", error)
            tapSays(LOCK, ofLock)
            refuse("setDeviceCredential", error)
            tapSays(FALLBACK, ofFallback)
        }
    }

    @Test
    fun `a grace period refused for a missing biometric names the switch above it`() {
        show(locked)
        val errors = listOf(AppLockChangeException.NoBiometricsEnrolled(), AppLockChangeException.NoSensor())
        errors.forEach { error ->
            refuse("setGrace", error)
            choice(R.string.app_lock_app_lock_grace_five_minutes).performScrollTo().performClick()
            rule.waitForIdle()
            rule.onNodeWithText(stringRes(R.string.app_lock_page_grace_needs_biometric)).assertIsDisplayed()
            expireNotice()
        }
    }

    @Test
    fun `a tap ignored during the prompt of a grace period does not hide why that one was refused`() {
        val prompt = CompletableDeferred<Unit>()
        val waiting =
            object : FakeAppLockPage(locked) {
                override suspend fun setGrace(grace: AppLockGrace) {
                    if (grace == AppLockGrace.FIVE_MINUTES) prompt.await()
                    throw if (prompt.isCompleted) {
                        AppLockChangeException.LockedOut()
                    } else {
                        AppLockChangeException
                            .Ignored()
                    }
                }
            }
        core.appLock =
            object : FakeAppLock() {
                override fun openPage(): AppLockPage = waiting
            }
        val viewModel = AppLockViewModel(core, screenInputsOf(AppLockRoute))
        viewModel.choose(AppLockGrace.FIVE_MINUTES)
        viewModel.choose(AppLockGrace.FIFTEEN_MINUTES)
        rule.waitForIdle()
        assertNull(viewModel.refusal.value)

        prompt.complete(Unit)
        rule.waitForIdle()
        assertTrue(viewModel.refusal.value?.reason is AppLockChangeException.LockedOut)
    }

    private fun same(
        error: AppLockChangeException,
        text: Int,
    ) = Triple(error, text, text)

    private fun tapSays(
        control: Int,
        text: Int,
    ) {
        switchOf(control).performClick()
        rule.waitForIdle()
        rule.onNodeWithText(stringRes(text)).assertIsDisplayed()
        expireNotice()
    }

    private val secured
        get() =
            rule.activity.window.attributes.flags and FLAG_SECURE != 0

    @Test
    fun `the window is secure from the tap that turns the lock on`() {
        show()
        assertFalse(secured)
        screen.stored = CompletableDeferred()
        switchOf(LOCK).performClick()
        rule.waitForIdle()
        assertTrue("the change is under way", secured)

        // Stored, and not yet told by the stream.
        screen.ahead = locked
        screen.stored.complete(Unit)
        rule.waitForIdle()
        assertTrue("between the two", secured)
        screen.ahead = null
        become(locked)
        assertTrue(secured)
        become(appLockPage())
        assertFalse(secured)
    }

    @Test
    fun `a lock that could not be turned on leaves the window as it was`() {
        show()
        screen.stored = CompletableDeferred()
        switchOf(LOCK).performClick()
        rule.waitForIdle()
        assertTrue(secured)
        screen.stored.completeExceptionally(AppLockChangeException.NotSaved())
        rule.waitForIdle()
        assertFalse(secured)
    }

    @Test
    fun `a rotation does not end the claim of an open prompt`() {
        show(locked)
        rule.activityRule.scenario.recreate()
        rule.waitForIdle()
        assertTrue(screen.script.commands.isEmpty())
    }

    @Test
    fun `leaving for another page ends the claim of an open prompt`() {
        show(locked)
        rule.runOnUiThread { checkNotNull(pages).navigate(FailureRoute) }
        rule.waitForIdle()
        assertEquals(listOf(Command("leave", emptyList())), screen.script.commands)
    }

    @Test
    fun `choosing another tab ends it too, though the page stays composed`() {
        show(locked)
        tabMovesTo(Lifecycle.State.STARTED)
        assertTrue("only paused", screen.script.commands.isEmpty())

        tabMovesTo(Lifecycle.State.CREATED)
        assertEquals(listOf(Command("leave", emptyList())), screen.script.commands)
        assertFalse(screen.script.closed)

        tabMovesTo(Lifecycle.State.RESUMED)
        assertEquals(1, screen.script.commands.size)
    }

    @Test
    fun `as a page it has its own bar and a way back`() {
        show()

        rule.onNodeWithText(stringRes(TITLE)).assertIsDisplayed()
        rule.onNode(hasContentDescription(stringRes(DesignR.string.page_back))).performClick()
        assertEquals(1, backs)
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `beside the list it draws no bar, has its heading and stays in its column`() {
        show(locked, PanePlacement.DetailPane)

        rule.onNode(hasContentDescription(stringRes(DesignR.string.page_back))).assertDoesNotExist()
        rule.onNode(isHeading() and hasText(stringRes(TITLE))).assertIsDisplayed()
        assertEquals(432f, switchOf(LOCK).getUnclippedBoundsInRoot().width.value, 1f)
    }

    @Test
    @Config(qualifiers = "pt-w320dp-h480dp", fontScale = 2f)
    fun `with a large font on a small phone every control is reached`() {
        show(locked)

        listOf(LOCK, FALLBACK).forEach { switchOf(it).performScrollTo().assertIsDisplayed() }
        CHOICES.forEach {
            val row = choice(it).performScrollTo().assertIsDisplayed()
            assertTrue(row.getUnclippedBoundsInRoot().height >= 48.dp)
        }
    }

    @Test
    fun `the ViewModel closes its object`() {
        val viewModel = AppLockViewModel(core, screenInputsOf(AppLockRoute))
        assertClosesItsHandles(viewModel, screen.script)
    }

    private companion object {
        const val SNACKBAR_MILLIS = 6_000L
    }
}
