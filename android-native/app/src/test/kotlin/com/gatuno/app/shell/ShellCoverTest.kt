package com.gatuno.app.shell

import androidx.compose.material3.Text
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.requestFocus
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.ServerChange
import com.gatuno.core.ffi.StartDestination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private val COVERS =
    ShellCovers(
        locked = { Text("lock cover") },
        changingServer = { Text("changing server cover") },
    )

/** The cover slot (`LOCK-C14`, `LOCK-A3`) and the "changing server" state of #551. */
@RunWith(RobolectricTestRunner::class)
internal class ShellCoverTest : ShellTest() {
    private fun show() {
        compose.setContent { fixture.Shell(ShellFixture.COMPACT, options = ShellOptions(COVERS)) }
        compose.waitForIdle()
    }

    @Test
    fun the_locked_state_shows_the_cover_and_hides_the_app_from_semantics() {
        show()
        screen("Home").assertIsDisplayed()

        tell(NAV.copy(cover = Cover.LOCKED))

        compose.onNodeWithText("lock cover").assertIsDisplayed()
        screen("Home").assertDoesNotExist()
        tab("Library").assertDoesNotExist()
    }

    @Test
    fun the_stack_underneath_is_kept_and_the_same_screen_shows_when_the_slot_empties() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        compose.onNodeWithText("inc BookDetails 0").performClick()

        tell(NAV.copy(cover = Cover.LOCKED))
        tell(NAV)

        screen("BookDetails 0").assertIsDisplayed()
        compose.onNodeWithText("count BookDetails 0 1").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun back_is_swallowed_while_the_cover_is_shown() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        tell(NAV.copy(cover = Cover.LOCKED))

        back()
        compose.runOnUiThread {
            fixture.screens.contexts
                .getValue("BookDetails 0")
                .navigator
                .back()
        }
        compose.waitForIdle()
        tell(NAV)

        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun focus_and_the_keyboard_are_dropped_when_the_cover_appears() {
        show()
        compose.onNodeWithTag("field Home").requestFocus()
        compose.waitForIdle()
        assertTrue(fixture.screens.focused)

        tell(NAV.copy(cover = Cover.LOCKED))

        assertFalse(fixture.screens.focused)
    }

    @Test
    fun a_tab_tap_does_nothing_under_the_cover_slot_so_the_selected_tab_is_kept() {
        show()
        tell(NAV.copy(cover = Cover.LOCKED))
        compose.runOnUiThread { fixture.shell.selectTab(1) }
        tell(NAV)

        screen("Home").assertIsDisplayed()
    }

    @Test
    fun changing_server_removes_every_host_from_composition_and_shows_only_the_cover() {
        show()
        fixture.screens.composed.clear()

        tell(NAV.copy(serverChange = ServerChange.CHANGING))

        compose.onNodeWithText("changing server cover").assertIsDisplayed()
        screen("Home").assertDoesNotExist()
        tab("Home").assertDoesNotExist()
        compose.runOnUiThread { fixture.screens.contexts.getValue("Home") }
        // Nothing builds a ViewModel while the core refuses: no screen is composed again.
        assertEquals(emptyList<String>(), fixture.screens.composed)
    }

    @Test
    fun a_sign_in_that_succeeds_under_the_lock_cover_shows_its_target_after_it() {
        show()
        open("Home", Destination.SignIn(ReturnTarget.BookDetails(BOOK)))
        tell(NAV.copy(cover = Cover.LOCKED))

        signedIn("SignIn", ReturnTarget.BookDetails(BOOK))
        tell(NAV)

        assertEquals(1, app.signedIns.size)
        screen("BookDetails 0").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
    }

    @Test
    fun navigation_events_are_dropped_while_the_core_refuses() {
        show()
        val home = fixture.screens.contexts.getValue("Home")
        tell(NAV.copy(serverChange = ServerChange.CHANGING))
        val opens = app.opens.size

        compose.runOnUiThread {
            home.navigator.open(Destination.BookDetails(BOOK))
            home.navigator.signedIn(null)
            home.navigator.back()
            fixture.shell.selectTab(1)
        }
        compose.waitForIdle()

        assertEquals(opens, app.opens.size)
        assertEquals(0, app.signedIns.size)
    }

    @Test
    fun a_screen_composed_under_the_cover_later_cannot_take_back() {
        show()
        tell(NAV.copy(cover = Cover.LOCKED))
        // Signing out under the cover pushes the landing: a new screen is composed under it.
        tell(NAV.copy(cover = Cover.LOCKED, standing = SIGNED_OUT))
        open("Home", Destination.BookDetails(BOOK))

        back()
        tell(NAV.copy(standing = SIGNED_OUT))

        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun changing_server_with_sign_in_above_home_pushes_it_when_the_hosts_come_back() {
        app.current = NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN, serverChange = ServerChange.CHANGING)
        compose.setContent { fixture.Shell(ShellFixture.COMPACT, options = ShellOptions(COVERS)) }
        compose.waitForIdle()
        compose.onNodeWithText("changing server cover").assertIsDisplayed()

        tell(NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN))

        screen("SignIn").assertIsDisplayed()
        assertEquals(0, app.signInClosedCalls)
    }

    @Test
    fun a_recreation_while_changing_reports_no_sign_in_closed() {
        val restoration = StateRestorationTester(compose)
        app.current = NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN)
        restoration.setContent { fixture.Shell(ShellFixture.COMPACT, options = ShellOptions(COVERS)) }
        compose.waitForIdle()
        screen("SignIn").assertIsDisplayed()

        app.current = app.current.copy(serverChange = ServerChange.CHANGING)
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()
        assertEquals(0, app.signInClosedCalls)

        tell(NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN))
        screen("SignIn").assertIsDisplayed()
        assertEquals(0, app.signInClosedCalls)
    }
}
