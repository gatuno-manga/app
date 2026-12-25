package com.gatuno.designsystem.components.organisms

import androidx.compose.material3.Text
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.AppNavTab
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private val TABS =
    listOf(
        AppNavTab("Home", ShellIcons.Home),
        AppNavTab("Library", ShellIcons.Library),
        AppNavTab("Books", ShellIcons.Browse),
    )

/** The tab item, the bottom bar, the rail and the top bar template. */
@RunWith(RobolectricTestRunner::class)
class NavigationComponentsTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun the_bar_items_are_buttons_with_a_label_a_selected_state_and_a_tap_action_and_no_visible_children() {
        val taps = mutableListOf<Int>()
        rule.setContent {
            GatunoTheme(
                ThemeChoice.Light,
                false,
            ) { AppBottomNavigationBar(AppNavState(TABS, 1), onSelect = { taps += it }) }
        }

        rule
            .onNodeWithContentDescription("Library")
            .assertIsSelected()
            .assert(hasClickAction())
            .assert(SemanticsMatcher("is a button") { it.config.getOrNull(SemanticsProperties.Role) == Role.Button })
            .assertHeightIsEqualTo(80.dp)
        rule.onNodeWithContentDescription("Home").assertIsNotSelected().performClick()
        rule.onNodeWithText("Library").assertDoesNotExist()
        assertEquals(listOf(0), taps)
    }

    @Test
    fun the_rail_is_80dp_wide_with_80dp_items() {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) { AppNavigationRail(AppNavState(TABS, 0), onSelect = {}) }
        }

        rule.onNodeWithContentDescription("Books").assertWidthIsEqualTo(80.dp).assertHeightIsEqualTo(80.dp)
    }

    @Test
    fun the_top_bar_has_a_title_an_optional_back_action_with_a_description_and_an_action_slot() {
        var backs = 0
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                AppTopBar(
                    title = "Settings",
                    back = BackAction("Back") { backs += 1 },
                    actions = { Text("action") },
                )
            }
        }

        rule.onNodeWithText("Settings").assertExists()
        rule.onNodeWithText("action").assertExists()
        rule.onNodeWithContentDescription("Back").performClick()
        assertEquals(1, backs)
    }

    @Test
    fun the_top_bar_without_a_title_has_no_heading() {
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { AppTopBar(title = null) } }
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)).assertDoesNotExist()
    }

    @Test
    fun the_top_bar_has_no_back_action_when_none_is_given() {
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { AppTopBar(title = "Home") } }

        rule.onNodeWithContentDescription("Back").assertDoesNotExist()
        rule.onNodeWithText("Home").assertExists()
    }
}
