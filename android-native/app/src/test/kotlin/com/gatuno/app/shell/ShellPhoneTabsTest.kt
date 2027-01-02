package com.gatuno.app.shell

import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import com.gatuno.app.ComposeHostRule
import com.gatuno.designsystem.components.ShellIcons
import com.gatuno.designsystem.components.molecules.AppNavState
import com.gatuno.designsystem.components.molecules.AppNavTab
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.HideNavigationBar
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
}
