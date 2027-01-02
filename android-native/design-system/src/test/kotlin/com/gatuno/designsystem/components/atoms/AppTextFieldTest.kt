package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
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
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.drawn
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.layoutOf
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode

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

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real pixels
    fun the_texts_of_an_error_are_in_the_text_colour_and_the_border_and_icon_in_the_error_colour() {
        var colors: ColorScheme? = null
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                colors = MaterialTheme.colorScheme
                Surface(color = MaterialTheme.colorScheme.background) {
                    AppTextField("a@b.c", {}, "Email", options = TextFieldOptions(errorText = "Required"))
                }
            }
        }
        rule.waitForIdle()
        val scheme = requireNotNull(colors)
        val drawn = rule.drawn()

        fun inks(bounds: Rect): Set<Color> =
            buildSet {
                for (x in bounds.left.toInt() until bounds.right.toInt()) {
                    for (y in bounds.top.toInt() until bounds.bottom.toInt()) add(drawn[x, y])
                }
            }

        fun bounds(text: String) = rule.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot
        for (text in listOf("Email", "Required")) {
            val inks = inks(bounds(text))
            assertTrue("$text has no text colour", scheme.onBackground in inks)
            assertFalse("$text is in the error colour", scheme.error in inks)
        }
        val error = bounds("Required")
        // The icon is before the text, and the border is over both.
        assertTrue("no error icon", scheme.error in inks(Rect(0f, error.top, error.left, error.bottom)))
        assertTrue("no error border", scheme.error in inks(Rect(0f, 0f, error.right, error.top)))
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun a_floating_label_that_wraps_stays_under_what_is_above_the_field() {
        val label = "Address of the page of the book"
        var value by mutableStateOf("abc")
        rule.setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f, 2f)) {
                GatunoTheme(ThemeChoice.Light, false) {
                    Column(Modifier.requiredWidth(260.dp)) {
                        Text("Above")
                        AppTextField(value, { value = it }, label)
                    }
                }
            }
        }

        fun node(text: String) = rule.onNodeWithText(text, useUnmergedTree = true).fetchSemanticsNode()

        fun assertUnderWhatIsAbove() {
            rule.waitForIdle()
            assertTrue("the label does not wrap", rule.layoutOf(label).lineCount > 1)
            val top = node(label).boundsInRoot.top
            val above = node("Above").boundsInRoot.bottom
            assertTrue("$top is over $above", top >= above)
        }

        // The label floats over the border with a text in the field, and in an empty one with the focus.
        assertUnderWhatIsAbove()
        value = ""
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.EditableText)).performClick()
        assertUnderWhatIsAbove()
    }
}
