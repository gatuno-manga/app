package com.gatuno.app.shell

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.junit4.StateRestorationTester
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Case (c) of the navigation contract (#551): signed out. */
@RunWith(RobolectricTestRunner::class)
internal class ShellSignedOutTest : ShellTest() {
    private fun show() {
        compose.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
    }

    @Test
    fun a_signed_in_only_destination_shown_is_replaced_by_the_settings_hub_and_back_does_not_return() {
        show()
        open("Home", Destination.Profile)
        screen("Profile").assertIsDisplayed()

        tell(NAV.copy(standing = SIGNED_OUT))

        screen("SettingsHub").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
        tab("Home").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
    }

    @Test
    fun a_destination_open_to_guests_stays_when_the_user_signs_out() {
        show()
        open("Home", Destination.BookDetails(BOOK))

        tell(NAV.copy(standing = SIGNED_OUT))

        screen("BookDetails 0").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun a_signed_in_only_destination_under_a_shown_guest_destination_is_removed_without_a_landing() {
        show()
        open("Home", Destination.RequestsList)
        open("RequestsList", Destination.BookDetails(BOOK))

        tell(NAV.copy(standing = SIGNED_OUT))

        screen("BookDetails 0").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
        screen("RequestsList").assertDoesNotExist()
    }

    @Test
    fun a_tab_that_is_not_shown_gets_no_landing_and_shows_what_was_under_the_removed_destination() {
        show()
        tapTab("Library")
        open("Library", Destination.RequestsList)
        tapTab("Home")
        screen("Home").assertIsDisplayed()

        tell(NAV.copy(standing = SIGNED_OUT))
        screen("Home").assertIsDisplayed()
        tapTab("Library")

        screen("Library").assertIsDisplayed()
        screen("RequestsList").assertDoesNotExist()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun a_stack_restored_while_signed_out_gets_the_same_removal() {
        val restoration = StateRestorationTester(compose)
        restoration.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
        open("Home", Destination.Profile)
        screen("Profile").assertIsDisplayed()

        app.current = NAV.copy(standing = SIGNED_OUT)
        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        screen("SettingsHub").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
    }

    @Test
    fun a_cover_that_is_shown_keeps_the_stack_and_what_case_c_gives_shows_when_it_empties() {
        show()
        open("Home", Destination.Profile)
        tell(NAV.copy(cover = Cover.LOCKED))
        screen("Profile").assertDoesNotExist() // under the cover: out of semantics

        // A Reset on the cover signs out while it is shown.
        tell(NAV.copy(cover = Cover.LOCKED, standing = SIGNED_OUT))
        tell(NAV.copy(standing = SIGNED_OUT))

        screen("SettingsHub").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
        assertTrue(app.opens == listOf<Destination>(Destination.Profile))
    }

    @Test
    fun a_survivor_is_rebuilt_from_its_current_inputs_not_the_ones_it_was_opened_with() {
        show()
        open("Home", Destination.RequestsList)
        open("RequestsList", Destination.BookDetails(BOOK))
        // What `replaceInputs` of a screen does: the current inputs live in the saved state of the entry.
        compose.runOnUiThread {
            val details =
                fixture.shell.stacks
                    .of(fixture.shell.stacks.tabs[0])
                    .last()
            details.savedStateHandle["bookId"] = BOOK_2.value
        }

        tell(NAV.copy(standing = SIGNED_OUT))

        screen("BookDetails 1").assertIsDisplayed()
    }
}
