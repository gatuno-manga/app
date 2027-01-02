package com.gatuno.app.shell

import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.StartDestination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The ways to the downloads (#986): a notification, and a page that opens them, and the way back. */
@RunWith(RobolectricTestRunner::class)
internal class ShellDownloadsTest : ShellTest() {
    private val requests get() = fixture.requests
    private val details = Destination.BookDetails(BOOK)

    private fun show() {
        compose.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
    }

    private fun notified() {
        compose.runOnUiThread { requests.ask(Destination.Library) }
        compose.waitForIdle()
    }

    @Test
    fun a_notification_opens_the_downloads_and_back_returns_to_the_page_it_was_tapped_from() {
        show()
        open("Home", details)

        notified()

        screen("Library").assertIsDisplayed()
        tab("Library").assertIsSelected()
        assertNull(requests.asked)
        back()
        screen("BookDetails 0").assertIsDisplayed()
        tab("Home").assertIsSelected()
        assertFalse(fixture.shell.returnToTab())
    }

    @Test
    fun one_that_started_the_app_opens_them_too() {
        requests.ask(Destination.Library)
        show()

        screen("Library").assertIsDisplayed()
    }

    @Test
    fun a_page_left_over_them_makes_room() {
        show()
        tapTab("Library")
        open("Library", details)

        open("BookDetails 0", Destination.Library)

        screen("Library").assertIsDisplayed()
        screen("BookDetails 0").assertDoesNotExist()
        // The user was on this tab: there is no other to go back to.
        assertFalse(fixture.shell.returnToTab())
    }

    @Test
    fun a_page_opened_from_them_goes_back_to_them_first() {
        show()
        notified()
        open("Library", details)

        back()
        screen("Library").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun a_tap_on_a_tab_forgets_the_way_back() {
        show()
        notified()
        tapTab("Books")
        tapTab("Library")

        assertFalse(fixture.shell.returnToTab())
    }

    @Test
    fun under_the_lock_it_waits_for_the_unlock() {
        app.current = NAV.copy(cover = Cover.LOCKED)
        show()
        notified()
        assertNotNull(requests.asked)

        tell(NAV)

        screen("Library").assertIsDisplayed()
    }

    @Test
    fun before_the_first_server_it_opens_nothing() {
        app.current = NAV.copy(start = StartDestination.WELCOME)
        show()
        notified()

        assertEquals(emptyList<Destination>(), app.opens)
        assertTrue(requests.asked != null)
    }
}
