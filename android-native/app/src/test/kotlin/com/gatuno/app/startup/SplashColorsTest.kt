package com.gatuno.app.startup

import android.content.Context
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.test.core.app.ApplicationProvider
import com.gatuno.app.ComposeHostRule
import com.gatuno.app.R
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * The window and the system splash are painted before Compose exists, from a colour resource
 * that repeats `color/app-background`. This fails when the resource and the theme differ.
 */
@RunWith(RobolectricTestRunner::class)
class SplashColorsTest {
    @get:Rule(order = 0)
    val host = ComposeHostRule()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private fun themeBackground(choice: ThemeChoice): Int {
        var background = 0
        rule.setContent { GatunoTheme(choice, false) { background = MaterialTheme.colorScheme.background.toArgb() } }
        rule.waitForIdle()
        return background
    }

    private fun windowBackground(): Int =
        ApplicationProvider.getApplicationContext<Context>().getColor(R.color.app_window_background)

    @Test
    @Config(qualifiers = "notnight")
    fun the_window_background_is_the_app_background_of_the_light_theme() {
        assertEquals(themeBackground(ThemeChoice.Light), windowBackground())
    }

    @Test
    @Config(qualifiers = "night")
    fun the_window_background_is_the_app_background_of_the_dark_theme() {
        assertEquals(themeBackground(ThemeChoice.Dark), windowBackground())
    }
}
