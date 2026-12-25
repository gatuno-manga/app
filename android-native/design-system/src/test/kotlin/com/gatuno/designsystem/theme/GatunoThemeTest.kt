package com.gatuno.designsystem.theme

import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.test.junit4.v2.createComposeRule
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class GatunoThemeTest {
    @get:Rule
    val rule = createComposeRule()

    private fun primaryUnder(
        choice: ThemeChoice,
        osMode: OsMode,
    ): Color? {
        var primary: Color? = null
        rule.setContent {
            GatunoTheme(choice, osMode == OsMode.Dark) { primary = MaterialTheme.colorScheme.primary }
        }
        rule.waitForIdle()
        return primary
    }

    @Test
    fun `light gives the Light scheme`() {
        assertEquals(LightColorScheme.primary, primaryUnder(ThemeChoice.Light, OsMode.Dark))
    }

    @Test
    fun `system with the OS in dark mode gives the Dark scheme`() {
        assertEquals(DarkColorScheme.primary, primaryUnder(ThemeChoice.System, OsMode.Dark))
    }

    @Test
    fun `system with the OS in light mode gives the Light scheme`() {
        assertEquals(LightColorScheme.primary, primaryUnder(ThemeChoice.System, OsMode.Light))
    }

    @Test
    fun `an icon outside a Surface is drawn in onBackground in every theme`() {
        var choice by mutableStateOf(ThemeChoice.Light)
        var content: Color? = null
        rule.setContent { GatunoTheme(choice, false) { content = LocalContentColor.current } }

        for (next in ThemeChoice.entries) {
            choice = next
            rule.waitForIdle()
            assertEquals(next.name, resolveTheme(next, OsMode.Light).colorScheme.onBackground, content)
        }
    }

    @Test
    fun `each named theme gives its own scheme`() {
        val schemes =
            mapOf(
                ThemeChoice.TrueDark to TrueDarkColorScheme,
                ThemeChoice.Dracula to DraculaColorScheme,
                ThemeChoice.Slate to SlateColorScheme,
            )
        schemes.forEach { (choice, scheme) ->
            assertEquals(scheme.surface, resolveTheme(choice, OsMode.Light).colorScheme.surface)
        }
    }
}
