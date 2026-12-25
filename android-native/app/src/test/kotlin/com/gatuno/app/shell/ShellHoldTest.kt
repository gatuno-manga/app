package com.gatuno.app.shell

import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedDispatcher
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.LaunchFocus
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ServerChange
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val EXPANDED = 900.dp
private const val MFA = "MfaSettings"

/** A page that holds the ways out of it (#866), at compact and expanded width. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1400dp-h900dp")
internal class ShellHoldTest : ShellTest() {
    private var width by mutableStateOf(ShellFixture.COMPACT)

    private fun show(at: Dp) {
        width = at
        compose.setContent { fixture.Shell(width) }
        compose.waitForIdle()
    }

    private fun act(step: () -> Unit) {
        compose.runOnUiThread(step)
        compose.waitForIdle()
    }

    private fun resize(to: Dp) = act { width = to }

    private fun hold(name: String) = act { fixture.screens.holding += name }

    private fun letGo(name: String) = act { fixture.screens.holding -= name }

    private fun showMfa(at: Dp) {
        show(at)
        open("Home", Destination.SettingsHub)
        open("SettingsHub", Destination.MfaSettings)
        screen(MFA).assertIsDisplayed()
    }

    private fun showHeldMfa(at: Dp) {
        showMfa(at)
        hold(MFA)
    }

    private fun tapRow(name: String) {
        compose.onNodeWithText("row $name").performClick()
        compose.waitForIdle()
    }

    /** A destination asked for from outside the screens, as a notification does. */
    private fun openFromOutside(destination: Destination) = act { fixture.shell.open(destination) }

    /** The pages that were asked to say why since the last time. */
    private fun assertTold(vararg names: String) {
        assertEquals(names.toList(), fixture.screens.told.toList())
        fixture.screens.told.clear()
    }

    private fun assertMfaHeld(times: Int = 1) {
        assertTold(*Array(times) { MFA })
        screen(MFA).assertIsDisplayed()
        assertFalse(MFA in fixture.screens.cleared)
    }

    private fun a_tap_on_the_selected_tab(at: Dp) {
        showHeldMfa(at)
        tapTab("Home")
        assertMfaHeld()

        letGo(MFA)
        tapTab("Home")
        screen("Home").assertIsDisplayed()
        assertTold()
    }

    @Test
    fun a_tap_on_the_selected_tab_does_not_pop_a_page_that_holds_at_compact_width() =
        a_tap_on_the_selected_tab(ShellFixture.COMPACT)

    @Test
    fun a_tap_on_the_selected_tab_does_not_pop_a_page_that_holds_at_expanded_width() =
        a_tap_on_the_selected_tab(EXPANDED)

    @Test
    fun another_settings_row_does_not_replace_a_page_that_holds() {
        showHeldMfa(EXPANDED)
        tapRow("AppLock")
        assertMfaHeld()
        screen("AppLock").assertDoesNotExist()

        letGo(MFA)
        tapRow("AppLock")
        screen("AppLock").assertIsDisplayed()
        assertTold()
    }

    @Test
    fun another_settings_row_does_not_replace_a_page_that_holds_after_the_window_widened() {
        showHeldMfa(ShellFixture.COMPACT)
        resize(EXPANDED)
        tapRow("AppLock")

        assertMfaHeld()
        screen("AppLock").assertDoesNotExist()
    }

    @Test
    fun the_row_of_the_page_itself_is_not_a_way_out() {
        show(EXPANDED)
        open("Home", Destination.SettingsHub)
        tapRow("AppLock")
        hold("AppLock")

        tapRow("AppLock")

        assertTold()
        compose.onNodeWithText("row AppLock").assertIsSelected()
    }

    @Test
    fun a_held_row_does_not_move_the_focus() {
        show(EXPANDED)
        open("Home", Destination.SettingsHub)
        hold("DownloadRules")

        tapRow("AppLock")

        assertTold("DownloadRules")
        compose.onNodeWithTag(DETAIL_PANE_TAG).assertIsNotFocused()
    }

    @Test
    fun another_tab_shows_and_the_page_is_there_to_return_to_with_its_hold() {
        showHeldMfa(ShellFixture.COMPACT)
        for (at in listOf(ShellFixture.COMPACT, EXPANDED)) {
            resize(at)
            tapTab("Library")
            screen("Library").assertIsDisplayed()
            tapTab("Home")
            assertMfaHeld(times = 0)

            tapTab("Home")
            assertMfaHeld()
            back()
            assertMfaHeld()
        }
    }

    @Test
    fun each_of_two_tabs_holds_its_own_page() {
        showHeldMfa(ShellFixture.COMPACT)
        tapTab("Library")
        open("Library", Destination.Certificates)
        hold("Certificates")

        tapTab("Library")
        assertTold("Certificates")
        screen("Certificates").assertIsDisplayed()

        letGo("Certificates")
        tapTab("Library")
        screen("Library").assertIsDisplayed()
        assertTold()
        tapTab("Home")
        tapTab("Home")
        assertMfaHeld()
    }

    @Test
    fun a_destination_from_outside_neither_covers_nor_replaces_a_page_that_holds() {
        showHeldMfa(ShellFixture.COMPACT)
        for (at in listOf(ShellFixture.COMPACT, EXPANDED)) {
            resize(at)
            openFromOutside(Destination.BookDetails(BOOK))
            assertMfaHeld()
            openFromOutside(Destination.SignIn(null))
            assertMfaHeld()
            openFromOutside(Destination.Profile)
            assertMfaHeld()
            // It shows already.
            openFromOutside(Destination.MfaSettings)
            assertMfaHeld(times = 0)
        }

        letGo(MFA)
        openFromOutside(Destination.BookDetails(BOOK))
        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun a_destination_of_another_tab_shows_unless_a_page_there_holds() {
        showHeldMfa(ShellFixture.COMPACT)
        openFromOutside(Destination.Browse(LaunchIntent(LaunchFocus.SEARCH, null)))
        screen("Browse").assertIsDisplayed()
        assertTold()

        open("Browse", Destination.Certificates)
        hold("Certificates")
        openFromOutside(Destination.Library)
        screen("Library").assertIsDisplayed()
        assertTold()
        openFromOutside(Destination.Browse(LaunchIntent(null, BrowseSort.TITLE_ASCENDING)))

        assertTold("Certificates")
        screen("Certificates").assertIsDisplayed()
        tapTab("Home")
        assertMfaHeld(times = 0)
    }

    @Test
    fun a_page_outside_the_tabs_holds_too() {
        show(ShellFixture.COMPACT)
        openFromOutside(Destination.SignIn(null))
        hold("SignIn")

        openFromOutside(Destination.Home)
        openFromOutside(Destination.BookDetails(BOOK))
        back()
        act { fixture.shell.back() }

        assertTold("SignIn", "SignIn", "SignIn", "SignIn")
        screen("SignIn").assertIsDisplayed()
    }

    @Test
    fun the_arrow_of_a_page_that_holds_does_not_leave_it() {
        showHeldMfa(ShellFixture.COMPACT)
        act {
            fixture.screens.contexts
                .getValue(MFA)
                .navigator
                .back()
        }
        assertMfaHeld()

        resize(EXPANDED)
        tab("Back").performClick()
        compose.waitForIdle()
        assertMfaHeld()
    }

    private fun gesture(step: OnBackPressedDispatcher.() -> Unit) =
        act { compose.activity.onBackPressedDispatcher.step() }

    private fun backEvent(progress: Float) = BackEventCompat(0f, 0f, progress, BackEventCompat.EDGE_LEFT)

    /** Held: nothing of what is behind the page shows during the gesture. */
    private fun heldBackGesture() {
        gesture { dispatchOnBackStarted(backEvent(0f)) }
        gesture { dispatchOnBackProgressed(backEvent(0.5f)) }
        screen("SettingsHub").assertDoesNotExist()
        screen("Home").assertDoesNotExist()
        gesture { onBackPressed() }
        assertMfaHeld()
    }

    @Test
    fun the_back_gesture_neither_previews_nor_leaves_a_page_that_holds() {
        showHeldMfa(ShellFixture.COMPACT)
        heldBackGesture()
    }

    @Test
    fun a_page_chosen_beside_the_list_still_holds_when_the_window_narrows() {
        showHeldMfa(EXPANDED)
        resize(ShellFixture.COMPACT)

        heldBackGesture()
        tapTab("Home")
        assertMfaHeld()

        letGo(MFA)
        back()
        screen("SettingsHub").assertIsDisplayed()
    }

    @Test
    fun the_default_page_beside_the_list_stays_while_it_holds() {
        show(EXPANDED)
        tellGlobal(GLOBAL.copy(settingsDetail = Destination.Profile))
        open("Home", Destination.SettingsHub)
        hold("Profile")

        tellGlobal(GLOBAL)
        screen("Profile").assertIsDisplayed()
        resize(ShellFixture.COMPACT)
        back()
        assertTold("Profile")
        screen("Profile").assertIsDisplayed()
    }

    private fun leaveTheAppAndReturn() {
        compose.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        compose.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        compose.waitForIdle()
    }

    private fun leaveTheTabAndReturn() {
        tapTab("Library")
        tapTab("Home")
    }

    @Test
    fun back_is_still_held_after_the_app_was_in_the_background() {
        showHeldMfa(ShellFixture.COMPACT)
        for (at in listOf(ShellFixture.COMPACT, EXPANDED, ShellFixture.COMPACT)) {
            resize(at)
            leaveTheAppAndReturn()
            back()
            assertMfaHeld()
        }
    }

    private fun assertThePageTakesBack() {
        fixture.screens.tookBack.clear()
        back()
        assertEquals(listOf(MFA), fixture.screens.tookBack)
        screen(MFA).assertIsDisplayed()
    }

    @Test
    fun what_a_page_does_on_back_comes_first_after_a_change_of_width_and_after_a_hold() {
        showMfa(EXPANDED)
        act { fixture.screens.takingBack += MFA }
        resize(ShellFixture.COMPACT)
        assertThePageTakesBack()

        hold(MFA)
        letGo(MFA)
        assertThePageTakesBack()
    }

    @Test
    fun what_a_page_does_on_back_comes_first_after_the_app_or_the_tab_was_left() {
        showMfa(ShellFixture.COMPACT)
        act { fixture.screens.takingBack += MFA }
        leaveTheAppAndReturn()
        assertThePageTakesBack()
        leaveTheTabAndReturn()
        assertThePageTakesBack()
    }

    /** Nothing of the page and of its hold is left. */
    private fun assertMfaIsGone() {
        screen(MFA).assertDoesNotExist()
        assertTrue(MFA in fixture.screens.cleared)
        tapTab("Home")
        screen("Home").assertIsDisplayed()
        assertTold()
    }

    private fun the_end_of_the_session(at: Dp) {
        showHeldMfa(at)
        tell(NAV.copy(standing = SIGNED_OUT))
        screen("SettingsHub").assertIsDisplayed()
        assertMfaIsGone()
    }

    @Test
    fun the_end_of_the_session_takes_a_page_that_holds_at_compact_width() = the_end_of_the_session(ShellFixture.COMPACT)

    @Test
    fun the_end_of_the_session_takes_a_page_that_holds_at_expanded_width() = the_end_of_the_session(EXPANDED)

    @Test
    fun the_end_of_the_session_takes_a_page_that_holds_in_a_tab_that_is_not_shown() {
        showHeldMfa(EXPANDED)
        tapTab("Library")
        tell(NAV.copy(standing = SIGNED_OUT))
        tapTab("Home")
        assertMfaIsGone()
    }

    @Test
    fun a_change_of_server_and_the_lock_cover_a_page_that_holds() {
        showHeldMfa(ShellFixture.COMPACT)
        for (at in listOf(ShellFixture.COMPACT, EXPANDED)) {
            resize(at)
            val covers = listOf(NAV.copy(serverChange = ServerChange.CHANGING), NAV.copy(cover = Cover.LOCKED))
            for (cover in covers) {
                tell(cover)
                screen(MFA).assertDoesNotExist()
                back()
                assertTold()
            }
            tell(NAV)
            assertMfaHeld(times = 0)
        }
        // The server changed, and the session ended with it.
        tell(NAV.copy(serverChange = ServerChange.CHANGING))
        tell(NAV.copy(standing = SIGNED_OUT))
        assertMfaIsGone()
    }

    @Test
    fun the_hold_ends_with_the_page() {
        showHeldMfa(ShellFixture.COMPACT)
        val entry = checkNotNull(fixture.shell.stacks.shown())
        assertTrue(fixture.shell.holds.holds(entry.id))

        // What the user cannot do, the shell still does.
        act { fixture.shell.stacks.popToRoot(0) }

        assertFalse(fixture.shell.holds.holds(entry.id))
        tapTab("Home")
        assertTold()
        assertEquals(1, fixture.shell.tabSignal(0).count)
    }
}
