package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Composable
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The semantics of both icon buttons; one subclass per variant. */
@RunWith(RobolectricTestRunner::class)
abstract class IconButtonContract {
    @get:Rule
    val rule = createComposeRule()

    @Composable
    abstract fun Button(onClick: (() -> Unit)?)

    private fun show(onClick: (() -> Unit)?) =
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { Button(onClick) } }

    @Test
    fun has_its_description_a_48dp_target_and_delivers_the_click() {
        var clicks = 0
        show { clicks++ }
        rule
            .onNodeWithContentDescription("Open")
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        assertEquals(1, clicks)
    }

    @Test
    fun without_a_callback_it_is_disabled() {
        show(null)
        rule.onNodeWithContentDescription("Open").assertIsNotEnabled()
    }
}

class AppIconButtonTest : IconButtonContract() {
    @Composable
    override fun Button(onClick: (() -> Unit)?) = AppIconButton(EyeIcon, "Open", onClick)
}

class AppFilledIconButtonTest : IconButtonContract() {
    @Composable
    override fun Button(onClick: (() -> Unit)?) = AppFilledIconButton(EyeIcon, "Open", onClick)
}
