package com.gatuno.app.shell

import androidx.activity.compose.setContent
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.StartDestination
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * What the user left on the screens is still there after the Activity is recreated (a rotation, a
 * theme switch), however the app was started (#817). The Activity here really is recreated, and its
 * content set again, as `MainActivity` does in `onCreate`.
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1400dp-h900dp")
internal class ShellRecreationTest : ShellTest() {
    private fun setShell(width: Dp) {
        compose.runOnUiThread { compose.activity.setContent { fixture.Shell(width) } }
        compose.waitForIdle()
    }

    private fun start(
        start: StartDestination,
        width: Dp = ShellFixture.COMPACT,
    ) {
        app.current = NAV.copy(start = start)
        setShell(width)
    }

    private fun finishSetUp() {
        screen("Welcome").assertIsDisplayed()
        tell(NAV.copy(start = StartDestination.HOME))
        screen("Home").assertIsDisplayed()
    }

    private fun recreate(width: Dp = ShellFixture.COMPACT) {
        val before = compose.activity
        compose.activityRule.scenario.recreate()
        assertTrue(before !== compose.activity)
        setShell(width)
    }

    private fun scroll(name: String) {
        compose.onNodeWithTag("list $name").performScrollToIndex(LINE)
        compose.waitForIdle()
    }

    private fun assertScrolled(name: String) {
        compose.onNodeWithText("line $name $LINE").assertIsDisplayed()
    }

    private fun assertBackLeavesTheApp() {
        assertFalse(compose.activity.isFinishing)
        back()
        assertTrue(compose.activity.isFinishing)
        screen("Welcome").assertDoesNotExist()
    }

    @Test
    fun the_scroll_is_kept_after_the_first_set_up() {
        start(StartDestination.WELCOME)
        finishSetUp()
        scroll("Home")

        recreate()
        assertScrolled("Home")

        // The next Activity starts on home as well, so it reads what this one saved.
        recreate()
        assertScrolled("Home")
    }

    @Test
    fun the_scroll_is_kept_on_a_start_with_a_saved_server() {
        start(StartDestination.HOME)
        scroll("Home")

        recreate()

        assertScrolled("Home")
    }

    @Test
    fun the_scroll_is_kept_when_the_recreation_turns_the_bar_into_the_rail() {
        start(StartDestination.WELCOME)
        finishSetUp()
        scroll("Home")

        recreate(ShellFixture.WIDE)
        assertScrolled("Home")

        recreate(ShellFixture.COMPACT)
        assertScrolled("Home")
    }

    @Test
    fun every_tab_keeps_its_stack_and_its_state_after_the_first_set_up() {
        start(StartDestination.WELCOME)
        finishSetUp()
        scroll("Home")
        open("Home", Destination.BookDetails(BOOK))
        scroll("BookDetails 0")
        tapTab("Library")
        open("Library", Destination.SettingsHub)
        compose.onNodeWithText("inc SettingsHub").performClick()

        recreate()

        tab("Library").assertIsSelected()
        compose.onNodeWithText("count SettingsHub 1").assertIsDisplayed()
        back()
        screen("Library").assertIsDisplayed()
        tapTab("Home")
        assertScrolled("BookDetails 0")
        back()
        assertScrolled("Home")
        assertBackLeavesTheApp()
    }

    @Test
    fun back_from_the_home_leaves_the_app_after_the_first_set_up() {
        start(StartDestination.WELCOME)
        finishSetUp()

        assertBackLeavesTheApp()
    }

    @Test
    fun back_from_the_home_leaves_the_app_after_the_first_set_up_and_a_recreation() {
        start(StartDestination.WELCOME)
        finishSetUp()

        recreate()

        assertBackLeavesTheApp()
    }

    @Test
    fun welcome_keeps_its_state_when_the_activity_is_recreated_before_the_set_up_ends() {
        start(StartDestination.WELCOME)
        scroll("Welcome")

        recreate()

        assertScrolled("Welcome")
        finishSetUp()
        assertBackLeavesTheApp()
    }

    @Test
    fun a_set_up_that_ends_while_the_activity_is_recreated_still_replaces_welcome() {
        start(StartDestination.WELCOME)

        app.current = NAV.copy(start = StartDestination.HOME)
        recreate()

        screen("Home").assertIsDisplayed()
        assertBackLeavesTheApp()
    }

    @Test
    fun the_panes_at_840dp_keep_the_page_and_its_state_after_the_first_set_up() {
        start(StartDestination.WELCOME, EXPANDED)
        finishSetUp()
        open("Home", Destination.SettingsHub)
        compose.onNodeWithText("row AppLock").performClick()
        compose.waitForIdle()
        scroll("AppLock")
        scroll("SettingsHub")

        recreate(EXPANDED)

        assertScrolled("AppLock")
        assertScrolled("SettingsHub")
        compose.onNodeWithText("row AppLock").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
        assertBackLeavesTheApp()
    }

    @Test
    fun the_chosen_page_is_kept_when_the_recreation_crosses_840dp_in_both_directions() {
        start(StartDestination.HOME, EXPANDED)
        open("Home", Destination.SettingsHub)
        compose.onNodeWithText("row AppLock").performClick()
        compose.waitForIdle()
        scroll("AppLock")
        scroll("SettingsHub")

        recreate(ShellFixture.WIDE)
        assertScrolled("AppLock")
        screen("SettingsHub").assertDoesNotExist()

        recreate(EXPANDED)
        assertScrolled("AppLock")
        assertScrolled("SettingsHub")
        back()
        screen("Home").assertIsDisplayed()
    }

    private companion object {
        const val LINE = 30
        val EXPANDED = 900.dp
    }

    @Test
    fun a_sign_in_after_a_recreation_opens_its_return_target_over_the_tab() {
        start(StartDestination.HOME)
        tapTab("Library")
        open("Library", Destination.SignIn(ReturnTarget.BookDetails(BOOK)))

        recreate()
        // The tabs are under the sign-in, so this Activity has not composed them yet.
        signedIn("SignIn", ReturnTarget.BookDetails(BOOK))

        screen("BookDetails 0").assertIsDisplayed()
        tab("Library").assertIsSelected()
        back()
        screen("Library").assertIsDisplayed()
    }
}
