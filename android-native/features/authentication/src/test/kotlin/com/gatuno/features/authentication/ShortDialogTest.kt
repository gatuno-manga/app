package com.gatuno.features.authentication

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.MfaCodeFieldError
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.designsystem.components.atoms.AppTextButtonTone
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.features.authentication.components.molecules.CodeInput
import com.gatuno.features.authentication.components.organisms.DisableQuestion
import com.gatuno.features.authentication.components.organisms.FormAction
import com.gatuno.features.authentication.components.organisms.Question
import com.gatuno.features.authentication.components.organisms.QuestionBody
import com.gatuno.features.authentication.components.organisms.ScrolledButtons
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.testing.fakes.mfaSettings
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val BODY = "body"

/**
 * The disable dialog in the height a keyboard leaves it in landscape. Its body is shown without the
 * window of a dialog: under Robolectric a text field in one never gets idle on a screen of this size.
 */
@RunWith(RobolectricTestRunner::class)
@Config(fontScale = 2f)
class ShortDialogTest {
    @get:Rule
    val rule = createComposeRule()

    private var height: Dp by mutableStateOf(400.dp)
    private var page by mutableStateOf(MfaPage(mfaSettings(MfaSettingsPhase.Enabled(7u))))
    private var sent = 0
    private var cancelled = 0

    @Composable
    private fun Dialog() {
        val parts = remember { FormParts() }
        val confirm = FormAction(stringRes(R.string.authentication_mfa_disable_button)) { sent++ }
        QuestionBody(parts) {
            DisableQuestion(page, CodeInput(TypedCode(), { sent++ }, {}), parts)
            ScrolledButtons(Question(confirm, AppTextButtonTone.Danger, { cancelled++ }, parts))
        }
    }

    @Test
    fun `the field shows when the keyboard opens, and its error and the buttons are scrolled to`() {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) { Box(Modifier.size(300.dp, height).testTag(BODY)) { Dialog() } }
        }
        rule.runOnIdle { height = 100.dp }
        rule.waitForIdle()
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
        assertFieldInView()
        rule.onNodeWithText(stringRes(DesignR.string.common_cancel)).assertIsNotDisplayed()

        rule.runOnIdle {
            page = page.copy(submit = 1, state = page.state.copy(codeError = MfaCodeFieldError.MISSING))
        }
        rule.waitForIdle()
        rule
            .onNodeWithText(stringRes(R.string.authentication_mfa_code_required), useUnmergedTree = true)
            .performScrollTo()
            .assertIsDisplayed()
        rule.onNode(button(R.string.authentication_mfa_disable_button)).performScrollTo().performClick()
        rule.onNode(button(DesignR.string.common_cancel)).performScrollTo().performClick()
        assertEquals(1 to 1, sent to cancelled)
    }

    /** The middle of the field, where the code is, is in the body. */
    private fun assertFieldInView() {
        val body = rule.onNodeWithTag(BODY).getBoundsInRoot()
        val field = rule.onNode(field(CODE_LABEL)).assertIsDisplayed().getBoundsInRoot()
        assertTrue("$field in $body", field.bottom > body.top + 40.dp && field.top < body.bottom - 40.dp)
    }
}
