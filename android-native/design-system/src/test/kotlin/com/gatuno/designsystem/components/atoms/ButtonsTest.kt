package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.width
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val LABEL = "Save"

/** The semantics every text-carrying button shares; one subclass per button and tone. */
@RunWith(RobolectricTestRunner::class)
abstract class ButtonContract {
    @get:Rule
    val rule = createComposeRule()

    @Composable
    abstract fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    )

    private val isButton = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button)

    private fun show(
        state: ButtonState = ButtonState.Enabled,
        onClick: () -> Unit = {},
    ) = rule.setContent { GatunoTheme(ThemeChoice.Light, false) { Button(state, onClick) } }

    @Test
    fun enabled_delivers_the_click() {
        var clicks = 0
        show(onClick = { clicks++ })
        rule
            .onNodeWithText(LABEL)
            .assertIsEnabled()
            .assert(isButton)
            .performClick()
        assertEquals(1, clicks)
    }

    @Test
    fun disabled_is_reported_and_swallows_the_click() {
        var clicks = 0
        show(ButtonState.Disabled, onClick = { clicks++ })
        rule.onNodeWithText(LABEL).assertIsNotEnabled().performClick()
        assertEquals(0, clicks)
    }

    @Test
    fun loading_keeps_name_role_and_state_and_swallows_the_click() {
        var clicks = 0
        show(ButtonState.Loading, onClick = { clicks++ })
        rule
            .onNodeWithText(LABEL)
            .assert(isButton)
            .assert(
                SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(R.string.common_loading)),
            ).performClick()
        assertEquals(0, clicks)
    }

    @Test
    fun idle_has_no_state_description() {
        show()
        rule.onNodeWithText(LABEL).assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription))
    }

    @Test
    fun loading_keeps_the_width() {
        var state by mutableStateOf(ButtonState.Enabled)
        rule.setContent { GatunoTheme(ThemeChoice.Light, false) { Button(state) {} } }
        val idle = rule.onNodeWithText(LABEL).getUnclippedBoundsInRoot().width
        state = ButtonState.Loading
        rule.waitForIdle()
        rule.onNodeWithText(LABEL).assertWidthIsEqualTo(idle)
    }
}

class AppButtonTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppButton(ButtonLabel(LABEL), onClick, state = state)
}

class AppTextButtonNeutralTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppTextButton(ButtonLabel(LABEL), onClick, tone = AppTextButtonTone.Neutral, state = state)
}

class AppTextButtonPrimaryTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppTextButton(ButtonLabel(LABEL), onClick, tone = AppTextButtonTone.Primary, state = state)
}

class AppTextButtonDangerTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppTextButton(ButtonLabel(LABEL), onClick, tone = AppTextButtonTone.Danger, state = state)
}

class AppOutlinedButtonNeutralTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppOutlinedButton(ButtonLabel(LABEL), onClick, tone = AppOutlinedButtonTone.Neutral, state = state)
}

class AppOutlinedButtonDangerTest : ButtonContract() {
    @Composable
    override fun Button(
        state: ButtonState,
        onClick: () -> Unit,
    ) = AppOutlinedButton(ButtonLabel(LABEL), onClick, tone = AppOutlinedButtonTone.Danger, state = state)
}

@RunWith(RobolectricTestRunner::class)
class ButtonSpokenNameTest {
    @get:Rule
    val rule = createComposeRule()

    @Test
    fun a_spoken_name_replaces_the_label_and_keeps_the_click() {
        var clicks = 0
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                AppTextButton(ButtonLabel(LABEL, spokenName = "$LABEL, all"), { clicks++ })
            }
        }

        rule.onNodeWithText(LABEL, useUnmergedTree = true).assertDoesNotExist()
        rule.onNodeWithContentDescription("$LABEL, all").performClick()
        assertEquals(1, clicks)
    }
}
