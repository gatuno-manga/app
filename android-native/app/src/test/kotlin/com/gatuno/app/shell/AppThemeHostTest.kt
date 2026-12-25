package com.gatuno.app.shell

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createComposeRule
import com.gatuno.app.ComposeHostRule
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.AppThemeListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakePreferences
import com.gatuno.testing.fakes.FakeSubscription
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private class WatchedThemes : FakePreferences() {
    lateinit var listener: AppThemeListener

    override fun subscribeAppTheme(listener: AppThemeListener): Subscription {
        this.listener = listener
        return FakeSubscription()
    }
}

/** The saved theme choice applied to the Compose theme (`SET-C1`, `SET-C2`, the applying part). */
@RunWith(RobolectricTestRunner::class)
class AppThemeHostTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val themes = WatchedThemes()
    private val core = FakeCore().apply { preferences = themes }

    @Test
    fun each_saved_choice_gives_its_scheme_and_a_changed_choice_re_themes_without_recreating() {
        var light = Color.Unspecified
        var dark = Color.Unspecified
        var background = Color.Unspecified
        var built = 0
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) { light = MaterialTheme.colorScheme.background }
            GatunoTheme(ThemeChoice.Dark, false) { dark = MaterialTheme.colorScheme.background }
            AppThemeHost(core) {
                background = MaterialTheme.colorScheme.background
                remember { built += 1 }
            }
        }
        assertNotEquals(light, dark)

        rule.runOnUiThread { themes.listener.value(AppTheme.DARK) }
        rule.waitForIdle()
        assertEquals(dark, background)

        rule.runOnUiThread { themes.listener.value(AppTheme.LIGHT) }
        rule.waitForIdle()
        assertEquals(light, background)

        // "System" follows the OS, which is light under Robolectric; the content was never recreated.
        rule.runOnUiThread { themes.listener.value(AppTheme.SYSTEM) }
        rule.waitForIdle()
        assertEquals(light, background)
        assertEquals(1, built)
    }

    @Test
    fun the_choices_map_one_to_one() {
        assertEquals(ThemeChoice.System, themeChoiceOf(AppTheme.SYSTEM))
        assertEquals(ThemeChoice.Light, themeChoiceOf(AppTheme.LIGHT))
        assertEquals(ThemeChoice.Dark, themeChoiceOf(AppTheme.DARK))
        assertEquals(ThemeChoice.TrueDark, themeChoiceOf(AppTheme.TRUE_DARK))
        assertEquals(ThemeChoice.Dracula, themeChoiceOf(AppTheme.DRACULA))
        assertEquals(ThemeChoice.Slate, themeChoiceOf(AppTheme.SLATE))
    }

    @Test
    fun status_bar_icons_are_dark_in_the_light_theme_and_light_in_the_others() {
        assertTrue(isLightTheme(ThemeChoice.Light, SystemMode.Dark))
        assertTrue(isLightTheme(ThemeChoice.System, SystemMode.Light))
        assertFalse(isLightTheme(ThemeChoice.System, SystemMode.Dark))
        listOf(ThemeChoice.Dark, ThemeChoice.TrueDark, ThemeChoice.Dracula, ThemeChoice.Slate).forEach {
            assertFalse(it.name, isLightTheme(it, SystemMode.Light))
        }
    }
}
