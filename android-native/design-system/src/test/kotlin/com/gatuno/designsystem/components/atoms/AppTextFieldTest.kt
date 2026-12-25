package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import com.gatuno.designsystem.R
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class AppTextFieldTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(
        options: TextFieldOptions = TextFieldOptions(),
        onChange: (String) -> Unit = {},
        initial: String = "",
    ) = rule.setContent {
        var value by mutableStateOf(initial)
        GatunoTheme(ThemeChoice.Light, false) {
            AppTextField(
                value = value,
                onValueChange = {
                    value = it
                    onChange(it)
                },
                label = "Email",
                options = options,
            )
        }
    }

    @Test
    fun shows_its_label_and_delivers_typed_text() {
        var last = ""
        show(onChange = { last = it })
        rule.onNodeWithText("Email").performTextInput("a@b.c")
        assertEquals("a@b.c", last)
    }

    @Test
    fun error_text_is_shown_and_announced_as_the_error() {
        show(TextFieldOptions(errorText = "Required"))
        rule.onNodeWithText("Required").assertExists()
        rule
            .onNode(SemanticsMatcher.expectValue(SemanticsProperties.Error, "Required"))
            .assertExists()
    }

    @Test
    fun no_error_semantics_without_an_error_text() {
        show()
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.Error)).assertDoesNotExist()
    }

    @Test
    fun disabled_field_is_reported_disabled() {
        show(TextFieldOptions(mode = FieldMode.Disabled))
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText)).assertIsNotEnabled()
    }

    @Test
    fun password_toggle_is_a_button_that_says_show_then_hide() {
        show(TextFieldOptions(mode = FieldMode.Password), initial = "secret")
        val show = stringRes(R.string.common_show_password)
        val hide = stringRes(R.string.common_hide_password)
        rule.onNodeWithContentDescription(hide).assertDoesNotExist()
        rule.onNodeWithContentDescription(show).performClick()
        rule.onNodeWithContentDescription(hide).assertExists()
        rule.onNodeWithContentDescription(show).assertDoesNotExist()
    }

    @Test
    fun no_toggle_without_password_mode() {
        show()
        rule.onNodeWithContentDescription(stringRes(R.string.common_show_password)).assertDoesNotExist()
    }

    @Test
    fun help_text_is_shown_until_an_error_takes_its_place() {
        show(TextFieldOptions(helpText = "8 characters"))
        rule.onNodeWithText("8 characters").assertExists()
    }

    @Test
    fun an_error_replaces_the_help_text() {
        show(TextFieldOptions(helpText = "8 characters", errorText = "Too short"))
        rule.onNodeWithText("Too short").assertExists()
        rule.onNodeWithText("8 characters").assertDoesNotExist()
    }

    @Test
    fun a_disabled_password_field_is_masked_and_its_toggle_does_nothing() {
        show(TextFieldOptions(mode = FieldMode.PasswordDisabled), initial = "secret")
        val drawn = SemanticsMatcher.expectValue(SemanticsProperties.EditableText, AnnotatedString("\u2022".repeat(6)))
        rule.onNode(drawn).assertIsNotEnabled()
        rule.onNodeWithContentDescription(stringRes(R.string.common_show_password)).assertIsNotEnabled()
    }

    @Test
    fun a_caller_that_owns_the_selection_gets_the_text_replaced() {
        var value by mutableStateOf(TextFieldValue("123456", TextRange(0, 6)))
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                AppTextField(value, { value = it }, "Code", options = TextFieldOptions(errorText = "Wrong"))
            }
        }
        rule.onNode(SemanticsMatcher.expectValue(SemanticsProperties.Error, "Wrong")).performTextInput("9")
        assertEquals("9", value.text)
        assertEquals(TextRange(1), value.selection)
    }
}
