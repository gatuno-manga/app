package com.gatuno.app.shell

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.StateRestorationTester
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.StartDestination
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Case (d) of the navigation contract (#551): the start destination. */
@RunWith(RobolectricTestRunner::class)
internal class ShellStartTest : ShellTest() {
    private fun show(start: StartDestination) {
        app.current = NAV.copy(start = start)
        compose.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
    }

    @Test
    fun it_starts_on_home_with_no_saved_stack() {
        show(StartDestination.HOME)

        screen("Home").assertIsDisplayed()
        tab("Home").assertIsSelected()
    }

    @Test
    fun it_starts_on_welcome_outside_the_tabs() {
        show(StartDestination.WELCOME)

        screen("Welcome").assertIsDisplayed()
        tab("Home").assertDoesNotExist()
    }

    @Test
    fun home_with_sign_in_above_it_has_two_entries_and_back_shows_home_and_reports_it_once() {
        show(StartDestination.HOME_WITH_SIGN_IN)

        screen("SignIn").assertIsDisplayed()
        back()

        screen("Home").assertIsDisplayed()
        assertEquals(1, app.signInClosedCalls)
        compose.runOnUiThread {
            fixture.screens.contexts
                .getValue("Home")
                .navigator
                .back()
        }
        compose.waitForIdle()
        assertEquals(1, app.signInClosedCalls)
    }

    @Test
    fun a_sign_in_that_case_b_removes_is_reported_once_too() {
        show(StartDestination.HOME_WITH_SIGN_IN)

        signedIn("SignIn", null)

        screen("Home").assertIsDisplayed()
        assertEquals(1, app.signInClosedCalls)
    }

    @Test
    fun welcome_to_home_resets_every_stack_and_welcome_cannot_be_reached_with_back() {
        show(StartDestination.WELCOME)

        tell(NAV.copy(start = StartDestination.HOME))

        screen("Home").assertIsDisplayed()
        tab("Home").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
        screen("Welcome").assertDoesNotExist()
    }

    @Test
    fun home_with_sign_in_to_home_resets_nothing() {
        show(StartDestination.HOME_WITH_SIGN_IN)
        back() // the user closes the sign-in screen
        open("Home", Destination.BookDetails(BOOK))
        tapTab("Library")
        open("Library", Destination.SettingsHub)

        tell(NAV.copy(start = StartDestination.HOME))

        screen("SettingsHub").assertIsDisplayed()
        tab("Library").assertIsSelected()
        tapTab("Home")
        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun home_with_sign_in_to_home_after_a_sign_in_resets_nothing() {
        show(StartDestination.HOME_WITH_SIGN_IN)
        signedIn("SignIn", null)
        open("Home", Destination.BookDetails(BOOK))

        tell(NAV.copy(start = StartDestination.HOME))

        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun an_activity_recreated_with_no_saved_stack_starts_on_the_current_value() {
        // Before first set-up finished: sign-in above home. Recreated after: home.
        show(StartDestination.HOME_WITH_SIGN_IN)
        screen("SignIn").assertIsDisplayed()
    }

    @Test
    fun an_activity_recreated_after_the_change_starts_on_home() {
        val restoration = StateRestorationTester(compose)
        app.current = NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN)
        restoration.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
        back()
        app.current = NAV.copy(start = StartDestination.HOME)

        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        screen("Home").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
    }

    @Test
    fun the_saved_stack_is_kept_on_recreation_and_sign_in_is_not_pushed_again() {
        val restoration = StateRestorationTester(compose)
        app.current = NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN)
        restoration.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()

        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        screen("SignIn").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
    }

    @Test
    fun the_entry_that_drops_the_saved_navigation_state_starts_from_the_start_value() {
        val restoration = StateRestorationTester(compose)
        var drop by mutableStateOf(false)
        restoration.setContent {
            fixture.Shell(
                ShellFixture.COMPACT,
                options = ShellOptions(dropSavedNavigation = drop),
            )
        }
        compose.waitForIdle()
        tapTab("Library")
        open("Library", Destination.SettingsHub)

        drop = true
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        screen("Home").assertIsDisplayed()
        tab("Home").assertIsSelected()
        screen("SettingsHub").assertDoesNotExist()
        tapTab("Library")
        screen("Library").assertIsDisplayed()
    }
}
