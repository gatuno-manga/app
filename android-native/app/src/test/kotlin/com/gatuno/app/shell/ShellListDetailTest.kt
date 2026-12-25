package com.gatuno.app.shell

import androidx.activity.BackEventCompat
import androidx.activity.OnBackPressedDispatcher
import androidx.activity.compose.BackHandler
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertContentDescriptionEquals
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.isFocused
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.viewmodel.compose.LocalViewModelStoreOwner
import com.gatuno.core.ffi.Cover
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ServerChange
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** List-detail of the settings pages (`SET-C16`, `SET-C17`, `SET-R7`, `USER-R3`, #594). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1400dp-h900dp")
internal class ShellListDetailTest : ShellTest() {
    private var width by mutableStateOf(ShellFixture.COMPACT)

    private fun show(at: Dp) {
        width = at
        compose.setContent { fixture.Shell(width) }
        compose.waitForIdle()
    }

    private fun resize(to: Dp) {
        compose.runOnUiThread { width = to }
        compose.waitForIdle()
    }

    private fun openSettings() = open("Home", Destination.SettingsHub)

    @Test
    fun at_839dp_the_list_is_one_screen_and_a_sub_page_is_its_own_screen() {
        show(839.dp)
        openSettings()
        screen("SettingsHub").assertIsDisplayed()
        compose.onNodeWithText("pane SettingsHub Page").assertIsDisplayed()
        screen("DownloadRules").assertDoesNotExist()

        open("SettingsHub", Destination.Profile)
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
        compose.onNodeWithTag(LIST_PANE_TAG).assertDoesNotExist()
    }

    @Test
    fun at_840dp_the_list_and_the_default_detail_show_side_by_side() {
        show(840.dp)
        openSettings()

        screen("SettingsHub").assertIsDisplayed()
        // `SET-C17`: the value of the app crate, not computed by the shell.
        screen("DownloadRules").assertIsDisplayed()
        compose.onNodeWithText("pane SettingsHub ListPane").assertIsDisplayed()
        compose.onNodeWithText("pane DownloadRules DetailPane").assertIsDisplayed()
        compose.onNodeWithContentDescription("Back").assertIsDisplayed()
        compose.onNodeWithTag(LIST_PANE_TAG).assertWidthIsEqualTo(400.dp)
    }

    @Test
    fun the_default_detail_follows_the_global_state() {
        show(900.dp)
        tellGlobal(GLOBAL.copy(settingsDetail = Destination.Profile))
        openSettings()

        screen("Profile").assertIsDisplayed()
        screen("DownloadRules").assertDoesNotExist()
        compose.onNodeWithText("row Profile").assertIsSelected()
        compose.onNodeWithText("row DownloadRules").assertIsNotSelected()
    }

    @Test
    fun the_detail_pane_is_at_most_720dp_wide() {
        show(1300.dp)
        openSettings()

        compose.onNodeWithTag(LIST_PANE_TAG).assertWidthIsEqualTo(400.dp)
        compose.onNodeWithTag(DETAIL_PANE_TAG).assertWidthIsEqualTo(720.dp)
    }

    @Test
    fun the_detail_pane_takes_the_room_left_when_it_is_under_720dp() {
        show(900.dp)
        openSettings()

        compose.onNodeWithTag(DETAIL_PANE_TAG).assertWidthIsEqualTo(420.dp)
    }

    @Test
    fun a_row_tap_replaces_the_sub_page_so_back_leaves_settings_for_the_tab() {
        show(900.dp)
        openSettings()
        compose.onNodeWithText("row Profile").performClick()
        compose.waitForIdle()
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertIsDisplayed()
        compose.onNodeWithText("row Profile").assertIsSelected()

        compose.onNodeWithText("row AppLock").performClick()
        compose.waitForIdle()
        screen("AppLock").assertIsDisplayed()
        compose.onNodeWithText("row AppLock").assertIsSelected()
        compose.onNodeWithText("row Profile").assertIsNotSelected()

        back()
        screen("Home").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun below_840dp_a_row_tap_pushes_so_back_returns_to_the_list() {
        show(800.dp)
        openSettings()
        compose.onNodeWithText("row Profile").performClick()
        compose.waitForIdle()
        screen("Profile").assertIsDisplayed()

        back()
        screen("SettingsHub").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun the_stack_is_the_same_when_the_width_crosses_840dp_in_either_direction() {
        show(800.dp)
        openSettings()
        open("SettingsHub", Destination.Profile)
        screen("Profile").assertIsDisplayed()

        resize(900.dp)
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertIsDisplayed()

        resize(800.dp)
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
        back()
        screen("SettingsHub").assertIsDisplayed()
    }

    @Test
    fun a_sub_page_open_at_840dp_is_the_screen_shown_below_it() {
        show(900.dp)
        openSettings()
        compose.onNodeWithText("row Profile").performClick()
        compose.waitForIdle()

        resize(800.dp)
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
        back()
        screen("SettingsHub").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun text_typed_in_the_detail_is_kept_when_the_width_crosses_840dp_in_both_directions() {
        show(800.dp)
        openSettings()
        open("SettingsHub", Destination.Profile)
        compose.onNodeWithTag("field Profile").performTextInput("https://example.org")

        resize(900.dp)
        compose.onNodeWithText("https://example.org").assertIsDisplayed()
        resize(800.dp)
        compose.onNodeWithText("https://example.org").assertIsDisplayed()
    }

    @Test
    fun the_open_sub_page_and_its_text_survive_a_recreation_in_both_layouts() {
        val restoration = StateRestorationTester(compose)
        restoration.setContent { fixture.Shell(900.dp) }
        compose.waitForIdle()
        openSettings()
        compose.onNodeWithText("row AppLock").performClick()
        compose.waitForIdle()
        compose.onNodeWithTag("field AppLock").performTextInput("kept")

        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        screen("AppLock").assertIsDisplayed()
        screen("SettingsHub").assertIsDisplayed()
        compose.onNodeWithText("kept").assertIsDisplayed()
        compose.onNodeWithText("row AppLock").assertIsSelected()
    }

    @Test
    fun a_tab_root_has_no_panes_at_840dp() {
        show(900.dp)
        screen("Home").assertIsDisplayed()
        compose.onNodeWithTag(LIST_PANE_TAG).assertDoesNotExist()
    }

    private fun tapRow(name: String) {
        compose.onNodeWithText("row $name").performClick()
        compose.waitForIdle()
    }

    private fun scroll(name: String) {
        compose.onNodeWithTag("list $name").performScrollToIndex(LINE)
        compose.waitForIdle()
    }

    private fun assertScrolled(name: String) = compose.onNodeWithText("line $name $LINE").assertIsDisplayed()

    @Test
    fun a_row_tap_after_the_window_widened_mid_stack_leaves_only_the_tab_under_the_panes() {
        show(800.dp)
        openSettings()
        open("SettingsHub", Destination.Profile)
        resize(900.dp)

        tapRow("AppLock")

        screen("AppLock").assertIsDisplayed()
        screen("Profile").assertDoesNotExist()
        compose.onNodeWithText("row AppLock").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun a_row_tap_keeps_the_scroll_and_the_view_model_of_the_list_and_clears_those_of_the_old_page() {
        show(900.dp)
        openSettings()
        scroll("SettingsHub")
        compose.onNodeWithText("inc SettingsHub").performClick()

        tapRow("Profile")
        tapRow("AppLock")

        assertScrolled("SettingsHub")
        compose.onNodeWithText("count SettingsHub 1").assertIsDisplayed()
        val screens = fixture.screens
        assertEquals(1, screens.created.count { it == "SettingsHub" })
        assertEquals(listOf("DownloadRules", "Profile"), screens.cleared)
        back()
        assertEquals(setOf("SettingsHub", "AppLock"), screens.cleared.drop(2).toSet())
    }

    @Test
    fun a_page_opened_from_another_screen_shows_beside_the_list_and_back_returns_to_that_screen() {
        show(900.dp)
        open("Home", Destination.BookDetails(BOOK))
        open("BookDetails 0", Destination.Profile)
        screen("Profile").assertIsDisplayed()
        screen("SettingsHub").assertIsDisplayed()

        back()
        screen("BookDetails 0").assertIsDisplayed()
    }

    @Test
    fun a_chosen_page_and_the_list_keep_what_the_user_left_when_the_width_crosses_840dp() {
        show(900.dp)
        openSettings()
        tapRow("Profile")
        scroll("SettingsHub")
        compose.onNodeWithTag("field Profile").performTextInput("typed")

        resize(800.dp)
        compose.onNodeWithText("typed").assertIsDisplayed()
        compose.onNodeWithText("pane Profile Page").assertIsDisplayed()
        resize(900.dp)

        compose.onNodeWithText("typed").assertIsDisplayed()
        assertScrolled("SettingsHub")
        assertEquals(1, fixture.screens.created.count { it == "SettingsHub" })
    }

    @Test
    fun a_signed_in_only_page_chosen_in_the_list_leaves_with_the_session() {
        show(900.dp)
        openSettings()
        tapRow("Profile")

        tell(NAV.copy(standing = SIGNED_OUT))

        screen("Profile").assertDoesNotExist()
        screen("SettingsHub").assertIsDisplayed()
        compose.onNodeWithText("row DownloadRules").assertIsSelected()
        back()
        screen("Home").assertIsDisplayed()
    }

    @Test
    fun a_page_chosen_in_a_tab_that_is_not_shown_leaves_with_the_session_and_gets_no_landing() {
        show(900.dp)
        openSettings()
        tapRow("Profile")
        tapTab("Library")

        tell(NAV.copy(standing = SIGNED_OUT))
        tapTab("Home")

        screen("Home").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun focus_moves_into_the_detail_when_a_row_is_tapped_and_only_then() {
        show(900.dp)
        openSettings()
        val pane = compose.onNodeWithTag(DETAIL_PANE_TAG)
        pane.assertIsNotFocused()

        tapRow("AppLock")
        pane.assertIsFocused().assertContentDescriptionEquals("App lock")

        // Leaving and coming back is a first composition again.
        back()
        openSettings()
        pane.assertIsNotFocused()
    }

    @Test
    fun the_title_of_the_detail_pane_is_the_name_of_its_page_and_the_bar_keeps_the_name_of_the_list() {
        show(900.dp)
        openSettings()
        compose.onNode(hasPaneTitle("Download network")).assertExists()

        tapRow("Profile")

        compose.onNode(hasPaneTitle("My Profile")).assertExists()
        compose.onNodeWithText("Profile and settings").assertIsDisplayed()
    }

    private fun hasPaneTitle(title: String) = SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, title)

    @Test
    fun a_cover_hides_both_panes_and_the_chosen_page_is_there_when_it_goes() {
        show(840.dp)
        openSettings()
        tapRow("AppLock")
        val covers: List<Pair<() -> Unit, () -> Unit>> =
            listOf(
                { tell(NAV.copy(cover = Cover.LOCKED)) } to { tell(NAV) },
                { tellGlobal(GLOBAL.copy(fatal = ErrorCode.Tls())) } to { tellGlobal(GLOBAL) },
                { tell(NAV.copy(serverChange = ServerChange.CHANGING)) } to { tell(NAV) },
            )

        for ((cover, uncover) in covers) {
            cover()
            screen("SettingsHub").assertDoesNotExist()
            screen("AppLock").assertDoesNotExist()
            compose.onNodeWithContentDescription("Back").assertDoesNotExist()

            uncover()
            screen("AppLock").assertIsDisplayed()
            compose.onNodeWithText("row AppLock").assertIsSelected()
        }
    }

    @Test
    fun the_chosen_page_and_both_scroll_positions_survive_process_death() {
        val restoration = StateRestorationTester(compose)
        restoration.setContent {
            // A new process has no ViewModel of the old one: only the saved state comes back.
            val owner = remember { FreshViewModels() }
            CompositionLocalProvider(LocalViewModelStoreOwner provides owner) { fixture.Shell(900.dp) }
        }
        compose.waitForIdle()
        openSettings()
        tapRow("AppLock")
        scroll("SettingsHub")
        scroll("AppLock")

        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        assertScrolled("SettingsHub")
        assertScrolled("AppLock")
        compose.onNodeWithText("row AppLock").assertIsSelected()
        assertEquals(2, fixture.screens.created.count { it == "AppLock" })
        back()
        screen("Home").assertIsDisplayed()
    }

    /** Narrow, a page pushed; wide, another chosen; narrow again. */
    private fun foldWithAChosenPage() {
        show(800.dp)
        openSettings()
        open("SettingsHub", Destination.Profile)
        resize(900.dp)
        tapRow("AppLock")
        resize(800.dp)
        screen("AppLock").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    private fun assertListThenHome() {
        screen("SettingsHub").assertIsDisplayed()
        screen("AppLock").assertDoesNotExist()
        compose.onNodeWithText("pane SettingsHub Page").assertIsDisplayed()
        back()
        screen("Home").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()
    }

    @Test
    fun back_below_840dp_from_a_page_chosen_above_it_shows_the_list_and_ends_the_page() {
        foldWithAChosenPage()

        back()

        assertTrue("AppLock" in fixture.screens.cleared)
        assertListThenHome()
    }

    @Test
    fun the_back_arrow_of_a_page_does_the_same_as_the_system_back() {
        foldWithAChosenPage()

        compose.runOnUiThread {
            fixture.screens.contexts
                .getValue("AppLock")
                .navigator
                .back()
        }
        compose.waitForIdle()

        assertListThenHome()
    }

    @Test
    fun back_shows_the_list_also_after_the_app_was_in_the_background() {
        foldWithAChosenPage()
        compose.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        compose.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        compose.waitForIdle()

        back()

        assertListThenHome()
    }

    @Test
    fun a_page_closed_below_840dp_is_not_the_one_beside_the_list_when_the_window_widens() {
        foldWithAChosenPage()
        back()

        resize(900.dp)

        screen("DownloadRules").assertIsDisplayed()
        compose.onNodeWithText("row AppLock").assertIsNotSelected()
        tapRow("AppLock")
        screen("AppLock").assertIsDisplayed()
    }

    private fun gesture(step: OnBackPressedDispatcher.() -> Unit) {
        compose.runOnUiThread { compose.activity.onBackPressedDispatcher.step() }
        compose.waitForIdle()
    }

    private fun backEvent(progress: Float) = BackEventCompat(0f, 0f, progress, BackEventCompat.EDGE_LEFT)

    @Test
    fun the_back_gesture_below_840dp_previews_the_list_and_a_cancelled_one_keeps_the_page() {
        foldWithAChosenPage()

        gesture { dispatchOnBackStarted(backEvent(0f)) }
        gesture { dispatchOnBackProgressed(backEvent(0.5f)) }
        screen("SettingsHub").assertIsDisplayed()
        screen("Home").assertDoesNotExist()

        gesture { dispatchOnBackCancelled() }
        screen("AppLock").assertIsDisplayed()
        screen("SettingsHub").assertDoesNotExist()

        gesture { dispatchOnBackStarted(backEvent(0f)) }
        gesture { dispatchOnBackProgressed(backEvent(0.5f)) }
        gesture { onBackPressed() }
        assertListThenHome()
    }

    @Test
    fun a_cancelled_back_gesture_and_a_switch_of_tabs_do_not_move_the_focus() {
        show(800.dp)
        openSettings()
        open("SettingsHub", Destination.Profile)
        resize(900.dp)

        gesture { dispatchOnBackStarted(backEvent(0f)) }
        gesture { dispatchOnBackProgressed(backEvent(0.5f)) }
        gesture { dispatchOnBackCancelled() }
        compose.onNodeWithTag(DETAIL_PANE_TAG).assertIsNotFocused()

        tapTab("Library")
        open("Library", Destination.SettingsHub)
        compose.onAllNodes(isFocused() and hasTestTag(DETAIL_PANE_TAG)).assertCountEquals(0)
        tapRow("AppLock")
        compose.onNodeWithTag(DETAIL_PANE_TAG).assertIsFocused()
    }

    @Test
    fun the_list_beside_a_pushed_page_is_the_same_each_time_the_window_widens() {
        show(800.dp)
        open("Home", Destination.Profile)
        resize(900.dp)
        scroll("SettingsHub")

        resize(800.dp)
        resize(900.dp)

        assertScrolled("SettingsHub")
        assertEquals(1, fixture.screens.created.count { it == "SettingsHub" })
    }

    private class FreshViewModels : ViewModelStoreOwner {
        override val viewModelStore = ViewModelStore()
    }

    private companion object {
        const val LINE = 30
    }

    @Test
    fun the_arrow_above_the_panes_asks_a_page_that_holds_back() {
        var held = 0
        var holding by mutableStateOf(false)
        width = 900.dp
        compose.setContent {
            fixture.Shell(width)
            // Composed after what the shell shows, as the page in the pane is.
            if (holding) BackHandler { held++ }
        }
        compose.waitForIdle()
        openSettings()
        compose.runOnUiThread { holding = true }
        compose.waitForIdle()

        compose.onNodeWithContentDescription("Back").performClick()
        compose.waitForIdle()
        assertEquals(1, held)
        screen("SettingsHub").assertIsDisplayed()
    }
}
