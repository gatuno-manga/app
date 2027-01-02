package com.gatuno.features.authentication

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.assertIsNotDisplayed
import androidx.compose.ui.test.assertIsNotFocused
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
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
import com.gatuno.features.authentication.components.organisms.ReconfigureQuestion
import com.gatuno.features.authentication.components.organisms.ShortQuestionBody
import com.gatuno.features.authentication.components.templates.FormParts
import com.gatuno.testing.fakes.mfaSettings
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/**
 * The two dialogs with a code in the height a keyboard leaves it in landscape. Its body is shown without the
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
    private val elsewhere = FocusRequester()

    @Composable
    private fun Dialog(question: MfaQuestion) {
        val parts = remember { FormParts() }
        val input = CodeInput(TypedCode(), { sent++ }, {})
        val confirm = FormAction(stringRes(question.action()), input.onSubmit)
        ShortQuestionBody(Question(confirm, AppTextButtonTone.Danger, { cancelled++ }, parts)) {
            when (question) {
                MfaQuestion.Reconfigure -> ReconfigureQuestion(page, input, parts)
                MfaQuestion.Disable -> DisableQuestion(page, input, parts)
            }
        }
    }

    private fun MfaQuestion.action() =
        when (this) {
            MfaQuestion.Reconfigure -> R.string.authentication_mfa_reconfigure_button
            MfaQuestion.Disable -> R.string.authentication_mfa_disable_button
        }

    @Test
    fun `the field shows when the keyboard opens, and its error and the buttons are scrolled to`() =
        assertReached(MfaQuestion.Disable)

    @Test
    fun `the field shows under the longer text of a reconfigure too`() = assertReached(MfaQuestion.Reconfigure)

    private fun assertReached(question: MfaQuestion) {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                Box(Modifier.size(560.dp, height)) {
                    Box(Modifier.size(1.dp).focusRequester(elsewhere).focusable())
                    Dialog(question)
                }
            }
        }
        rule.runOnIdle { height = 116.dp }
        rule.waitForIdle()
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
        assertFieldInView()
        rule.onNodeWithText(stringRes(DesignR.string.common_cancel)).assertIsNotDisplayed()

        assertErrorTakesFocus()
        rule
            .onNodeWithText(stringRes(R.string.authentication_mfa_code_required), useUnmergedTree = true)
            .performScrollTo()
            .assertIsDisplayed()
        rule.onNode(button(question.action())).performScrollTo().performClick()
        rule.onNode(button(DesignR.string.common_cancel)).performScrollTo().performClick()
        assertEquals(1 to 1, sent to cancelled)
    }

    /** An error takes the user back to the field from wherever the focus is. */
    private fun assertErrorTakesFocus() {
        rule.runOnIdle { elsewhere.requestFocus() }
        rule.onNode(field(CODE_LABEL)).assertIsNotFocused()
        rule.runOnIdle {
            page = page.copy(submit = 1, state = page.state.copy(codeError = MfaCodeFieldError.MISSING))
        }
        rule.waitForIdle()
        rule.onNode(field(CODE_LABEL)).assertIsFocused()
    }

    /** The whole field shows, with the line the code is typed on: nothing of it is cut. */
    private fun assertFieldInView() {
        val field = rule.onNode(field(CODE_LABEL)).assertIsDisplayed()
        assertEquals(field.getUnclippedBoundsInRoot(), field.getBoundsInRoot())
    }
}
