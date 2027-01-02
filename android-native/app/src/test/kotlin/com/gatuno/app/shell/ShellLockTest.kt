package com.gatuno.app.shell

import androidx.activity.compose.setContent
import androidx.compose.material3.Text
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.requestFocus
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.StartDestination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private val LOCKED = NAV.copy(cover = Cover.LOCKED)
private val COVER = ShellOptions(ShellCovers(locked = { Text("lock cover") }))

/**
 * Nothing of the app is in composition under the lock cover (#431): no screen, and no dialog, sheet or
 * menu, each of which is a window of its own that would lie above the cover.
 */
@RunWith(RobolectricTestRunner::class)
internal class ShellLockTest : ShellTest() {
    private fun show() {
        compose.runOnUiThread { compose.activity.setContent { fixture.Shell(ShellFixture.COMPACT, options = COVER) } }
        compose.waitForIdle()
    }

    private fun recreate() {
        compose.activityRule.scenario.recreate()
        show()
    }

    private fun openWindows() =
        compose.runOnUiThread {
            fixture.screens.dialog = true
            fixture.screens.menu = true
        }

    private fun assertOnlyTheCover() {
        compose.onNodeWithText("lock cover").assertIsDisplayed()
        // One window, and in it no text but that of the cover.
        compose.onAllNodes(isRoot()).assertCountEquals(1)
        compose
            .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text), useUnmergedTree = true)
            .assertCountEquals(1)
    }

    @Test
    fun a_dialog_and_a_menu_that_were_open_are_gone_with_the_screen() {
        show()
        openWindows()
        compose.waitForIdle()
        compose.onNodeWithText("dialog Home").assertIsDisplayed()
        compose.onNodeWithText("popup Home").assertIsDisplayed()

        tell(LOCKED)

        assertOnlyTheCover()
    }

    @Test
    fun a_dialog_asked_for_under_the_cover_shows_only_after_it() {
        show()
        tell(LOCKED)

        openWindows()
        compose.waitForIdle()
        assertOnlyTheCover()

        tell(NAV)
        compose.onNodeWithText("dialog Home").assertIsDisplayed()
    }

    /** The restart of #924 carries the saved state to a process that starts locked. */
    @Test
    fun saved_state_restored_into_a_locked_app_composes_no_screen() {
        show()
        openWindows()
        compose.waitForIdle()

        app.current = LOCKED
        recreate()

        assertOnlyTheCover()
    }

    @Test
    fun a_locked_start_composes_no_screen_until_the_unlock() {
        app.current = LOCKED
        show()
        assertOnlyTheCover()
        assertEquals(emptyList<String>(), fixture.screens.composed)

        tell(NAV)
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun a_recreation_under_the_cover_composes_no_screen_and_loses_nothing() {
        show()
        compose.onNodeWithText("inc Home").performClick()
        compose.onNodeWithTag("list Home").performScrollToIndex(LINE)
        open("Home", Destination.BookDetails(BOOK))
        compose.onNodeWithText("inc BookDetails 0").performClick()
        tell(LOCKED)
        fixture.screens.composed.clear()
        val viewModels = fixture.screens.created.toList()

        repeat(3) {
            recreate()
            assertOnlyTheCover()
        }
        assertEquals(emptyList<String>(), fixture.screens.composed)

        tell(NAV)
        compose.onNodeWithText("count BookDetails 0 1").assertIsDisplayed()
        back()
        compose.onNodeWithText("count Home 1").assertIsDisplayed()
        compose.onNodeWithText("line Home $LINE").assertIsDisplayed()
        assertEquals("no ViewModel was built again", viewModels, fixture.screens.created)
    }

    @Test
    fun what_is_opened_under_the_cover_shows_only_after_it() {
        show()
        tell(LOCKED)
        compose.runOnUiThread { fixture.shell.open(Destination.BookDetails(BOOK)) }
        compose.waitForIdle()
        assertOnlyTheCover()

        tell(NAV)
        screen("BookDetails 0").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun a_locked_start_with_sign_in_above_home_shows_it_after_the_unlock() {
        app.current = LOCKED.copy(start = StartDestination.HOME_WITH_SIGN_IN)
        show()
        assertOnlyTheCover()

        tell(NAV.copy(start = StartDestination.HOME_WITH_SIGN_IN))
        screen("SignIn").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
        assertEquals(1, app.signInClosedCalls)
    }

    @Test
    fun a_page_of_a_session_that_ended_under_the_cover_is_gone_with_its_view_model() {
        show()
        open("Home", Destination.Profile)
        tell(LOCKED)
        repeat(2) { recreate() }

        // What a reset gives: signed out first, then unlocked.
        tell(LOCKED.copy(standing = SIGNED_OUT))
        assertOnlyTheCover()
        assertTrue("Profile" in fixture.screens.cleared)

        tell(NAV.copy(standing = SIGNED_OUT))
        screen("SettingsHub").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
    }

    /** While it moves, a cover is drawn in an overlay of the whole tab and not in its page (`BOOK-C12`). */
    @Test
    fun a_lock_while_a_cover_moves_to_its_page_leaves_only_the_lock_cover() {
        show()
        fixture.screens.covers
            .getValue("Home")
            ?.tapped(CARD, null)
        compose.mainClock.autoAdvance = false
        compose.runOnUiThread { fixture.shell.open(Destination.BookDetails(BOOK)) }
        repeat(A_FEW_FRAMES) { compose.mainClock.advanceTimeByFrame() }
        compose.onNodeWithTag("cover Home").assertExists()
        compose.onNodeWithTag("cover BookDetails").assertExists()

        compose.runOnUiThread { app.tell(LOCKED) }
        repeat(2) { compose.mainClock.advanceTimeByFrame() }
        assertOnlyTheCover()
        compose.onNodeWithTag("cover BookDetails").assertDoesNotExist()

        compose.mainClock.autoAdvance = true
        tell(NAV)
        screen("BookDetails 0").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
        compose.onNodeWithTag("cover Home").assertIsDisplayed()
        compose.onNodeWithTag("cover BookDetails").assertDoesNotExist()
    }

    @Test
    fun back_leaves_neither_the_cover_nor_the_app_and_pops_nothing() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        tell(LOCKED)
        recreate()

        repeat(3) { back() }

        assertFalse(compose.activity.isFinishing)
        assertOnlyTheCover()
        tell(NAV)
        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun nothing_under_the_cover_keeps_or_takes_the_focus() {
        show()
        compose.onNodeWithTag("field Home").requestFocus()
        tell(LOCKED)
        assertFalse(fixture.screens.focused)

        tell(NAV)
        assertFalse(fixture.screens.focused)
    }

    private companion object {
        const val LINE = 30
        const val A_FEW_FRAMES = 5
    }
}
