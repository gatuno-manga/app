package com.gatuno.app.shell

import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.gatuno.app.ComposeHostRule
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.AppNavTab
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.HideNavigationBar
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** The bottom bar makes way for a screen with actions of its own there (`HideNavigationBar`, #580). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
internal class ShellPhoneTabsTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val compose = createComposeRule()

    @Test
    fun the_bar_is_off_only_while_a_screen_asks_and_the_banner_stays() {
        var asks by mutableStateOf(false)
        compose.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                val tabs = AppNavState(listOf(AppNavTab("Home", ShellIcons.Home)), 0)
                PhoneTabs(tabs, ShellBanner(BannerVisibility.Visible, null), {}) {
                    Text("page")
                    if (asks) HideNavigationBar()
                }
            }
        }
        compose.onNodeWithContentDescription("Home").assertIsDisplayed()

        asks = true
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Home").assertDoesNotExist()
        compose.onNodeWithText("Offline: showing saved data").assertIsDisplayed()

        asks = false
        compose.waitForIdle()
        compose.onNodeWithContentDescription("Home").assertIsDisplayed()
    }

    /** What is said over the foot keeps clear of the gesture area only when nothing else does. */
    @Test
    fun the_foot_is_the_gesture_area_only_with_neither_bar_nor_banner() {
        var asks by mutableStateOf(false)
        var banner by mutableStateOf(BannerVisibility.Hidden)
        var foot = 0
        compose.setContent {
            val density = LocalDensity.current
            GestureNavigation()
            GatunoTheme(ThemeChoice.Light, false) {
                val tabs = AppNavState(listOf(AppNavTab("Home", ShellIcons.Home)), 0)
                PhoneTabs(tabs, ShellBanner(banner, null), {}) { said ->
                    foot = said.getBottom(density)
                    if (asks) HideNavigationBar()
                }
            }
        }
        compose.waitForIdle()
        assertEquals("the bar keeps clear", 0, foot)

        asks = true
        compose.waitForIdle()
        assertEquals(GESTURES, foot)

        banner = BannerVisibility.Visible
        compose.waitForIdle()
        assertEquals("the banner keeps clear", 0, foot)
    }

    /** A window whose gesture area is [GESTURES] pixels high. */
    @Composable
    private fun GestureNavigation() {
        val view = LocalView.current
        SideEffect {
            val area = Insets.of(0, 0, 0, GESTURES)
            val insets = WindowInsetsCompat.Builder().setInsets(WindowInsetsCompat.Type.navigationBars(), area)
            ViewCompat.dispatchApplyWindowInsets(view, insets.build())
        }
    }

    private companion object {
        const val GESTURES = 48
    }
}
