package com.gatuno.designsystem.components

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.components.atoms.AppButton
import com.gatuno.designsystem.components.atoms.AppFilledIconButton
import com.gatuno.designsystem.components.atoms.AppSwitch
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.components.molecules.book.BookTypeBadge
import com.gatuno.designsystem.theme.AA_TEXT
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.OsMode
import com.gatuno.designsystem.theme.OwnThemes
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.designsystem.theme.contrast
import com.gatuno.designsystem.theme.resolveTheme
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs

private const val CONTROL = "control"
private const val SMALLEST_FILL = 0.2

/**
 * What is drawn on a `primary` fill, measured as pixels, in the five themes. Robolectric does not
 * draw the ripple of a press; it has the colour and the alpha of the focused state.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(qualifiers = "xxxhdpi")
class PrimaryFillLookTest {
    @get:Rule
    val rule = createComposeRule()

    private var theme by mutableStateOf(ThemeChoice.Light)
    private val focus = FocusRequester()
    private lateinit var inputMode: InputModeManager

    private fun show(control: @Composable (Modifier) -> Unit) =
        rule.setContent {
            val input = LocalInputModeManager.current
            SideEffect { inputMode = input }
            GatunoTheme(theme, false) {
                Box(Modifier.padding(16.dp)) { control(Modifier.testTag(CONTROL).focusRequester(focus)) }
            }
        }

    /** In each theme the control has the [fill], and something on it that stands out from the fill. */
    private fun assertReadable(fill: (ThemeChoice) -> Color) =
        OwnThemes.forEach { choice ->
            theme = choice
            rule.mainClock.advanceTimeByFrame()
            rule.waitForIdle()
            val colors = colorsOf(rule.drawn())
            val (filled, other) = colors.keys.partition { it.isCloseTo(fill(choice)) }
            val share = filled.sumOf(colors::getValue).toDouble() / colors.values.sum()
            assertTrue("$choice: the fill covers $share", share > SMALLEST_FILL)
            val best = other.maxOf { contrast(it, fill(choice)) }
            assertTrue("$choice: $best", best >= AA_TEXT)
        }

    /** How often each colour is in the middle of the control: not in its corners, which show what is behind. */
    private fun colorsOf(screen: PixelMap): Map<Color, Int> {
        val bounds = rule.onNodeWithTag(CONTROL).fetchSemanticsNode().boundsInRoot
        val inset = bounds.height / 4
        val rows = (bounds.top + inset).toInt()..(bounds.bottom - inset).toInt()
        val columns = (bounds.left + inset).toInt()..(bounds.right - inset).toInt()
        return rows.flatMap { y -> columns.map { x -> screen[x, y] } }.groupingBy { it }.eachCount()
    }

    private fun Color.isCloseTo(other: Color) =
        maxOf(abs(red - other.red), abs(green - other.green), abs(blue - other.blue)) < 0.01f

    private fun primary(choice: ThemeChoice) = resolveTheme(choice, OsMode.Light).colorScheme.primary

    private fun darkened(choice: ThemeChoice) = Color.Black.copy(alpha = 0.1f).compositeOver(primary(choice))

    /** The focus of a keyboard: with the finger a button takes none. */
    @OptIn(ExperimentalComposeUiApi::class)
    private fun focusControl() {
        rule.runOnIdle { inputMode.requestInputMode(InputMode.Keyboard) }
        rule.runOnIdle { assertTrue(focus.requestFocus()) }
        rule.waitForIdle()
    }

    @Test
    fun the_label_of_a_filled_button() {
        show { AppButton(ButtonLabel("Save"), {}, it) }
        assertReadable(::primary)
    }

    @Test
    fun the_label_of_a_focused_filled_button_has_a_dark_overlay() {
        show { AppButton(ButtonLabel("Save"), {}, it) }
        focusControl()
        assertReadable(::darkened)
    }

    @Test
    fun the_indicator_of_a_loading_button() {
        rule.mainClock.autoAdvance = false
        show { AppButton(ButtonLabel("Save"), {}, it, ButtonState.Loading) }
        assertReadable(::primary)
    }

    @Test
    fun the_icon_of_a_filled_icon_button() {
        show { AppFilledIconButton(CheckIcon, "Save", {}, it) }
        assertReadable(::primary)
    }

    @Test
    fun the_kind_on_the_badge_of_a_book() {
        show { BookTypeBadge(BookKind.Manga, it) }
        assertReadable(::primary)
    }

    @Test
    fun the_knob_of_a_switch_that_is_on() {
        show { AppSwitch(checked = true, it) }
        assertReadable(::primary)
    }
}
