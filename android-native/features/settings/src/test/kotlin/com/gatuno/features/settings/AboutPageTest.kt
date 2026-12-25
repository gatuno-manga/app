package com.gatuno.features.settings

import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LogFileList
import com.gatuno.featureapi.PanePlacement
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import com.gatuno.designsystem.R as DesignR

private val EXPORT = R.string.settings_settings_export_logs
private val OPEN = R.string.settings_settings_open_logs

@RunWith(RobolectricTestRunner::class)
class AboutPageTest {
    @get:Rule
    val rule = createComposeRule()

    private val page = AboutFixture()

    /** The notice with this text is shown in a live region. */
    private fun assertSaid(message: Int) {
        val polite = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        rule.onNode(hasText(stringRes(message)) and (polite or hasAnyAncestor(polite))).assertIsDisplayed()
    }

    @Test
    fun the_share_action_hands_the_helper_every_file_newest_first_and_starts_what_it_built() {
        page.show(rule)

        rule.tap(EXPORT)

        assertEquals(listOf(listOf(current, rotated)), page.intents.shared)
        assertEquals(listOf(page.intents.share), page.launcher.shared)
        assertTrue(page.intents.viewed.isEmpty() && page.launcher.opened.isEmpty())
    }

    @Test
    fun the_open_action_hands_the_helper_the_newest_file_only_and_starts_what_it_built() {
        page.show(rule)

        rule.tap(OPEN)

        assertEquals(listOf(current), page.intents.viewed)
        assertEquals(listOf(page.intents.view), page.launcher.opened)
        assertTrue(page.intents.shared.isEmpty() && page.launcher.shared.isEmpty())
    }

    @Test
    fun with_no_app_for_the_logs_each_action_says_so() {
        page.launcher.hasApp = false
        page.show(rule)

        rule.tap(EXPORT)
        assertSaid(R.string.settings_logs_no_receiver)

        rule.tap(OPEN)
        assertSaid(R.string.settings_logs_no_viewer)
        rule.onNodeWithText(stringRes(R.string.settings_logs_no_receiver)).assertDoesNotExist()
    }

    @Test
    fun with_nothing_logged_the_page_says_so_and_starts_nothing() {
        page.settings.answer = { LogFileList(emptyList()) }
        page.show(rule)

        rule.tap(EXPORT)
        assertSaid(R.string.settings_logs_empty)
        rule.tap(OPEN)
        assertSaid(R.string.settings_logs_empty)

        assertTrue(page.launcher.shared.isEmpty() && page.launcher.opened.isEmpty())
    }

    @Test
    fun a_file_the_helper_refuses_is_said_and_nothing_starts() {
        page.intents.refuses = true
        page.show(rule)

        rule.tap(OPEN)

        assertSaid(R.string.settings_logs_failed)
        assertTrue(page.launcher.opened.isEmpty())
    }

    @Test
    fun a_refused_command_shows_the_message_of_its_code_and_the_next_tap_works() {
        page.settings.answer = { throw ErrorCode.ChangingServer() }
        page.show(rule)
        rule.tap(EXPORT)
        assertSaid(DesignR.string.error_code_changing_server)

        page.settings.answer = { LogFileList(listOf(current.path)) }
        rule.tap(EXPORT)

        assertEquals(listOf(listOf(current)), page.intents.shared)
    }

    @Test
    fun a_second_tap_after_the_first_ended_lists_the_files_again() {
        page.show(rule)

        rule.tap(EXPORT)
        rule.tap(EXPORT)

        assertEquals(
            2,
            page.settings.screens
                .single()
                .script.commands.size,
        )
        assertEquals(2, page.launcher.shared.size)
    }

    @Test
    fun each_row_is_one_button_with_its_title_and_description_and_the_caption_is_silent() {
        page.show(rule)

        val button = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)
        val rows =
            listOf(
                EXPORT to R.string.settings_settings_export_logs_desc,
                OPEN to R.string.settings_settings_open_logs_desc,
            )
        for ((title, description) in rows) {
            rule
                .onNode(hasText(stringRes(title)) and hasText(stringRes(description)))
                .assertHasClickAction()
                .assert(button)
        }
        rule.onNodeWithText(stringRes(R.string.settings_settings_diagnostics_section)).assertDoesNotExist()
    }

    @Test
    fun the_page_has_its_own_bar_with_back_and_in_a_pane_only_its_heading() {
        page.show(rule)
        rule.onNodeWithContentDescription(stringRes(DesignR.string.page_back)).performClick()
        assertEquals(1, page.backs)

        page.pane = PanePlacement.DetailPane
        rule.waitForIdle()

        rule.onNodeWithContentDescription(stringRes(DesignR.string.page_back)).assertDoesNotExist()
        rule.onNode(hasText(stringRes(R.string.settings_about_title)) and isHeading()).assertIsDisplayed()
    }
}
