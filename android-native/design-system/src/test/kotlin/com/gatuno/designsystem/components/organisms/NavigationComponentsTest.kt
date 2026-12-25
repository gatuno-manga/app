package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.toSize
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.AppNavTab
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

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
    fun the_cutout_is_added_to_the_80dp_of_the_rail() {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                AppNavigationRail(
                    AppNavState(TABS, 0),
                    onSelect = {},
                    modifier = Modifier.testTag("rail"),
                    windowInsets = WindowInsets(left = 40.dp),
                )
            }
        }

        rule.onNodeWithContentDescription("Library").assertWidthIsEqualTo(80.dp)
        rule.onNodeWithTag("rail").assertWidthIsEqualTo(120.dp)
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_longest_label_fits_the_rail_and_the_80dp_height_at_every_font_scale() {
        var scale by mutableFloatStateOf(1f)
        var label = DpSize.Zero
        rule.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
                GatunoTheme(ThemeChoice.Light, false) {
                    val text = rememberTextMeasurer().measure("Biblioteca", MaterialTheme.typography.labelSmall)
                    label = with(LocalDensity.current) { text.size.toSize().toDpSize() }
                    AppNavigationRail(AppNavState(listOf(AppNavTab("Biblioteca", ShellIcons.Library)), 0), {})
                }
            }
        }

        for (next in listOf(1f, 1.5f, 2f)) {
            scale = next
            rule.waitForIdle()
            assertTrue("$label is no real size", label.width > 40.dp)
            rule
                .onNodeWithContentDescription("Biblioteca")
                .assertWidthIsAtLeast(maxOf(80.dp, label.width))
                .assertHeightIsEqualTo(80.dp)
            // 12 dp, the 32 dp pill and 4 dp are above the label.
            assertTrue("$label at $next", label.height <= 32.dp)
        }
    }

    @Test
    fun the_top_bar_draws_its_icons_in_the_colour_of_its_title() {
        var icons: Color? = null
        var titles: Color? = null
        rule.setContent {
            GatunoTheme(ThemeChoice.Dark, false) {
                titles = MaterialTheme.colorScheme.onBackground
                AppTopBar(title = "Settings", actions = { icons = LocalContentColor.current })
            }
        }

        rule.waitForIdle()
        assertEquals(titles, icons)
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
