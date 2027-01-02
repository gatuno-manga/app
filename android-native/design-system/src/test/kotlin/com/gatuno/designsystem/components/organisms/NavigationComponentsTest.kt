package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.luminance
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
import androidx.compose.ui.test.getUnclippedBoundsInRoot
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
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.toSize
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.atoms.AppIconButton
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.AppNavTab
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.HeroColors
import com.gatuno.designsystem.theme.LightColorScheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.assertWhole
import com.gatuno.testing.layoutOf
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

@Composable
private fun AtFontScale(
    scale: Float,
    content: @Composable () -> Unit,
) {
    CompositionLocalProvider(LocalDensity provides Density(1f, scale)) {
        GatunoTheme(ThemeChoice.Light, false, content = content)
    }
}

private const val LONG_TITLE = "Autenticação em dois fatores"

/** A bar with a title that needs two lines between its back arrow and its action. */
@Composable
private fun LongTitleBar() =
    AppTopBar(LONG_TITLE, Modifier.requiredWidth(390.dp), BackAction("Back") {}) {
        AppIconButton(ShellIcons.Home, "Home", {})
    }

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
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_bottom_bar_shows_every_label_whole_in_a_320dp_window_at_every_font_scale() {
        val labels = listOf("Início", "Biblioteca", "Livros")
        val tabs = AppNavState(labels.map { AppNavTab(it, ShellIcons.Library) }, 0)
        var scale by mutableFloatStateOf(1f)
        var width by mutableStateOf(400.dp)
        // A new font scale recreates the Activity, so each one is a composition of its own here.
        rule.setContent {
            key(scale) { AtFontScale(scale) { AppBottomNavigationBar(tabs, {}, Modifier.requiredWidth(width)) } }
        }

        for (next in listOf(0.85f, 1f, 1.3f, 2f)) {
            scale = next
            width = 400.dp
            rule.waitForIdle()
            val roomy = rule.layoutOf("Biblioteca").size
            width = 320.dp
            rule.waitForIdle()
            labels.forEach(rule::assertWhole)
            rule.onNodeWithContentDescription("Biblioteca").assertHeightIsEqualTo(80.dp)
            // The label gives up only what does not fit.
            val narrow = rule.layoutOf("Biblioteca").size
            if (next < 2f) assertEquals(roomy, narrow) else assertTrue("$narrow", narrow.width in 95..107)
        }
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_top_bar_is_64dp_at_font_scale_1_and_grows_so_that_its_title_is_never_cut() {
        var scale by mutableFloatStateOf(1f)
        rule.setContent {
            AtFontScale(scale) { AppTopBar("Página", Modifier.testTag("bar")) }
        }

        rule.onNodeWithTag("bar").assertHeightIsEqualTo(64.dp)
        for (next in listOf(1f, 1.3f, 2f)) {
            scale = next
            rule.waitForIdle()
            rule.assertWhole("Página")
        }
        assertTrue(rule.onNodeWithTag("bar").getUnclippedBoundsInRoot().height > 64.dp)
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun a_title_that_fits_one_line_is_drawn_at_its_whole_size_at_every_font_scale() {
        var scale by mutableFloatStateOf(1f)
        rule.setContent {
            key(scale) {
                AtFontScale(scale) {
                    Column(Modifier.requiredWidth(390.dp)) {
                        AppTopBar("Meu Perfil", back = BackAction("Back") {})
                        Text("Meu Perfil ", style = MaterialTheme.typography.titleLarge, maxLines = 1)
                    }
                }
            }
        }

        for (next in listOf(0.85f, 1f, 1.15f, 1.3f, 1.7f, 2f)) {
            scale = next
            rule.waitForIdle()
            val (bar, plain) = listOf("Meu Perfil", "Meu Perfil ").map(rule::layoutOf)
            assertEquals(1, bar.lineCount)
            assertEquals(plain.layoutInput.style.fontSize, bar.layoutInput.style.fontSize)
            assertEquals(plain.size.height, bar.size.height)
            val end = "Meu Perfil".length
            assertEquals(plain.getHorizontalPosition(end, true), bar.getHorizontalPosition(end, true), 0f)
            assertEquals(plain.getLineBaseline(0), bar.getLineBaseline(0), 0f)
        }
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun a_long_title_takes_two_lines_and_is_smaller_only_where_those_are_not_enough() {
        var scale by mutableFloatStateOf(1f)
        rule.setContent { key(scale) { AtFontScale(scale) { LongTitleBar() } } }

        for (next in listOf(1f, 1.3f, 2f)) {
            scale = next
            rule.waitForIdle()
            rule.assertWhole(LONG_TITLE)
            val layout = rule.layoutOf(LONG_TITLE)
            assertEquals(2, layout.lineCount)
            val size =
                with(Density(1f, next)) {
                    layout.layoutInput.style.fontSize
                        .toPx()
                }
            assertTrue("$size at $next", size in 20f..20f * next)
        }
    }

    @Test
    fun the_logo_bar_is_64dp_at_every_font_scale() {
        rule.setContent { AtFontScale(2f) { AppLogoBar(Modifier.testTag("bar")) } }
        rule.onNodeWithTag("bar").assertHeightIsEqualTo(64.dp)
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

    @Test
    fun over_a_picture_the_icons_of_the_bar_are_light_in_the_light_theme() {
        val inks = mutableMapOf<TopBarGround, Color>()
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                Column {
                    TopBarGround.entries.forEach { ground ->
                        AppTopBar(title = null, ground = ground) { inks[ground] = LocalContentColor.current }
                    }
                }
            }
        }

        assertEquals(LightColorScheme.onBackground, inks[TopBarGround.Clear])
        assertEquals(LightColorScheme.onBackground, inks[TopBarGround.Page])
        assertEquals(HeroColors.ink, inks[TopBarGround.Picture])
    }

    /** The worst picture is a white one, at the alpha of the backdrop, over a light page. */
    @Test
    fun the_scrim_keeps_the_icons_legible_over_any_picture() {
        val behind = HeroColors.scrim.compositeOver(Color.White)

        assertTrue(contrast(HeroColors.ink, behind) >= 3f)
    }

    private fun contrast(
        light: Color,
        dark: Color,
    ): Float = (light.luminance() + 0.05f) / (dark.luminance() + 0.05f)
}
