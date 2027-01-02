package com.gatuno.app.shell

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ffi.Standing
import com.gatuno.core.ffi.StartDestination
import com.gatuno.designsystem.book.CoverSpot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Cases (a) and (b) of the navigation contract (#551): `open` and "signed in". */
@RunWith(RobolectricTestRunner::class)
internal class ShellNavigationTest : ShellTest() {
    private fun show(start: StartDestination = StartDestination.HOME) {
        app.current = NAV.copy(start = start)
        compose.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
    }

    private val details = Destination.BookDetails(BOOK)

    @Test
    fun open_pushes_the_destination_the_command_answers_when_it_is_the_asked_one() {
        show()
        open("Home", details)

        assertEquals(listOf<Destination>(details), app.opens)
        screen("BookDetails 0").assertIsDisplayed()
        // `HOME-C16`: it opens under the tab, so the bar stays and the opener's tab stays selected.
        tab("Home").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun open_pushes_what_the_command_answers_when_it_differs_from_the_asked_one() {
        show()
        app.current = NAV.copy(standing = SIGNED_OUT)
        tell(app.current)

        open("Home", Destination.RequestsList)

        assertEquals(listOf<Destination>(Destination.RequestsList), app.opens)
        screen("SignIn").assertIsDisplayed()
        screen("RequestsList").assertDoesNotExist()
        // A destination outside the tabs covers the bar (`HOME-R4`).
        tab("Library").assertDoesNotExist()
    }

    @Test
    fun a_tab_destination_selects_its_tab() {
        show()
        open("Home", Destination.Library)

        tab("Library").assertIsSelected()
        screen("Library").assertIsDisplayed()
    }

    /** `BOOK-C10`: each opening is a new screen with its own inputs, also for equal intents on an open list. */
    @Test
    fun a_launch_intent_opens_a_new_books_list_each_time_also_over_an_open_one() {
        show()
        tapTab("Books")
        compose.onNodeWithText("inc Browse").performClick()
        val byTitle = Destination.Browse(LaunchIntent(null, BrowseSort.TITLE_ASCENDING))

        repeat(2) {
            open("Browse", byTitle)
            tab("Books").assertIsSelected()
            compose.onNodeWithText("count Browse 0").assertIsDisplayed()
            compose.onNodeWithText("inc Browse").performClick()
        }

        // The second opening took the place of the first, over the root of the tab.
        assertEquals(List(3) { "Browse" }, fixture.screens.created.filter { it == "Browse" })
        assertEquals(listOf("Browse"), fixture.screens.cleared)
        back()
        compose.onNodeWithText("count Browse 1").assertIsDisplayed()
        assertEquals(listOf("Browse", "Browse"), fixture.screens.cleared)
    }

    @Test
    fun a_pushed_destination_goes_on_the_stack_of_the_current_tab() {
        show()
        tapTab("Library")
        open("Library", Destination.SettingsHub)

        screen("SettingsHub").assertIsDisplayed()
        tab("Library").assertIsSelected()
        back()
        screen("Library").assertIsDisplayed()
        tapTab("Home")
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun signed_in_with_a_return_target_replaces_the_authentication_screens() {
        show()
        app.tell(NAV.copy(standing = SIGNED_OUT))
        compose.waitForIdle()
        open("Home", Destination.RequestsList)
        app.tell(NAV)
        compose.waitForIdle()

        signedIn("SignIn", ReturnTarget.RequestsList)

        assertEquals(listOf<ReturnTarget?>(ReturnTarget.RequestsList), app.signedIns)
        screen("RequestsList").assertIsDisplayed()
        tab("Home").assertIsSelected()
        // Back does not return to the sign-in screen.
        back()
        screen("Home").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
    }

    @Test
    fun signed_in_with_no_target_closes_the_authentication_screens_over_the_settings_hub() {
        show()
        open("Home", Destination.SettingsHub)
        app.tell(NAV.copy(standing = SIGNED_OUT))
        compose.waitForIdle()
        open("SettingsHub", Destination.SignIn(null))
        screen("SignIn").assertIsDisplayed()

        signedIn("SignIn", null)

        screen("SettingsHub").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
    }

    @Test
    fun signed_in_with_no_target_closes_the_authentication_screens_over_home() {
        show()
        app.tell(NAV.copy(standing = SIGNED_OUT))
        compose.waitForIdle()
        open("Home", Destination.SignIn(null))

        signedIn("SignIn", null)

        screen("Home").assertIsDisplayed()
        screen("SignIn").assertDoesNotExist()
        tab("Home").assertIsSelected()
    }

    @Test
    fun sign_up_and_the_challenge_are_authentication_screens_too() {
        show()
        app.tell(NAV.copy(standing = Standing.SignedOut(Destination.SettingsHub)))
        compose.waitForIdle()
        open("Home", Destination.SignIn(null))
        open("SignIn", Destination.SignUp(null))
        open("SignUp", Destination.MfaChallenge(null))

        signedIn("MfaChallenge", null)

        screen("Home").assertIsDisplayed()
        screen("SignUp").assertDoesNotExist()
        screen("SignIn").assertDoesNotExist()
    }

    /** `BOOK-C12`: the same book can be open in two tabs, each with the card of its own. */
    @Test
    fun the_card_that_opened_a_book_is_known_in_its_own_tab_only() {
        show()
        val cover = ImageResource.Cover(BOOK, "https://example.com/1.png")
        fixture.screens.covers
            .getValue("Home")
            ?.tapped(CoverSpot(BOOK, "row"), cover)
        open("Home", details)
        assertEquals(cover, fixture.screens.covers["BookDetails 0"]?.coverOf(BOOK))

        tapTab("Books")
        open("Browse", details)

        assertNotNull(fixture.screens.covers["BookDetails 0"])
        assertNull(fixture.screens.covers["BookDetails 0"]?.coverOf(BOOK))
    }
}
