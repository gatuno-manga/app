package com.gatuno.app.shell

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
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
}
