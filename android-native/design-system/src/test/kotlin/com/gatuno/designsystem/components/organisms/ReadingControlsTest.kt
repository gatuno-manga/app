package com.gatuno.designsystem.components.organisms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasAnyAncestor
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import androidx.compose.ui.unit.width
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingStep
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme
import com.gatuno.designsystem.components.molecules.reading.ReadingValues
import com.gatuno.designsystem.components.molecules.reading.StepPlace
import com.gatuno.designsystem.components.molecules.reading.SteppedValue
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.assertWhole
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val group = SemanticsMatcher.keyIsDefined(SemanticsProperties.SelectableGroup)
private val switch = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch)
private val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

private fun state(text: String) = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, text)

private val defaults =
    ReadingValues(
        theme = ReadingTheme.Standard,
        font = ReadingFont.Serif,
        alignment = ReadingAlignment.Left,
        numbers =
            mapOf(
                ReadingNumber.FontSize to SteppedValue(19, StepPlace.Between),
                ReadingNumber.LineHeight to SteppedValue(18, StepPlace.Between),
                ReadingNumber.LetterSpacing to SteppedValue(0, StepPlace.AtLower),
                ReadingNumber.WordSpacing to SteppedValue(32, StepPlace.AtUpper),
                ReadingNumber.LineWidth to SteppedValue(null, StepPlace.AtLower),
            ),
        italicsSuppressed = false,
        rulerOn = false,
        dyslexiaPresetOn = false,
    )

/** The reading controls over plain values (`SET-C4`, `READ-C15`, `READ-C19` to `READ-C21`, `READ-A3`). */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ReadingControlsTest {
    @get:Rule
    val rule = createComposeRule()

    private var values by mutableStateOf(defaults)
    private val changes = mutableListOf<ReadingChange>()
    private var opened = 0
    private var closed = 0
    private val notices = SnackbarHostState()

    private fun show(content: @Composable () -> Unit) {
        rule.setContent { GatunoTheme(ThemeChoice.Dark, false) { content() } }
        rule.waitForIdle()
    }

    private fun showControls() =
        show {
            Box(Modifier.verticalScroll(rememberScrollState())) {
                ReadingControls(values, changes::add, { opened++ })
            }
        }

    private fun showSheet() = show { ReadingAccessibilitySheet(values, notices, changes::add, { closed++ }) }

    private fun with(
        number: ReadingNumber,
        value: Int?,
        place: StepPlace,
    ) {
        values = values.copy(numbers = values.numbers + (number to SteppedValue(value, place)))
        rule.waitForIdle()
    }

    private fun tap(node: SemanticsMatcher) {
        rule.onNode(node).performScrollTo().performClick()
        rule.waitForIdle()
    }

    private fun button(name: Int) = rule.onNodeWithContentDescription(stringRes(name)).performScrollTo()

    @Test
    fun the_themes_are_one_named_radio_group_and_a_tap_asks_for_one() {
        showControls()
        val themes = radio and hasAnyAncestor(group and hasContentDescription(stringRes(R.string.reading_theme_title)))
        rule.onAllNodes(themes).assertCountEquals(4)
        rule.onNode(themes and hasText(stringRes(R.string.reading_theme_standard))).assertIsSelected()

        tap(themes and hasText(stringRes(R.string.reading_theme_cream)))
        // The one shown is asked for too: an earlier tap can be on its way.
        tap(themes and hasText(stringRes(R.string.reading_theme_standard)))

        assertEquals(
            listOf<ReadingChange>(ReadingChange.Theme(ReadingTheme.Cream), ReadingChange.Theme(ReadingTheme.Standard)),
            changes,
        )
        rule.onNode(themes and hasText(stringRes(R.string.reading_theme_standard))).assertIsSelected()
    }

    @Test
    fun a_choice_says_its_name_and_its_value_and_its_menu_marks_the_current_one() {
        showControls()
        val font = hasContentDescription(stringRes(R.string.reading_font_family))
        rule.onNode(font).assert(state(stringRes(R.string.reading_font_serif)))

        tap(font)
        rule
            .onAllNodes(radio and hasAnyAncestor(SemanticsMatcher.keyIsDefined(SemanticsProperties.IsPopup)))
            .assertCountEquals(5)
        rule.onNode(radio and hasText(stringRes(R.string.reading_font_serif))).assertIsSelected()
        rule.onNode(radio and hasText(stringRes(R.string.reading_font_atkinson))).performClick()
        rule.waitForIdle()

        assertEquals(listOf<ReadingChange>(ReadingChange.Font(ReadingFont.Atkinson)), changes)
        rule.onNode(radio and hasText(stringRes(R.string.reading_font_atkinson))).assertDoesNotExist()

        tap(hasContentDescription(stringRes(R.string.reading_alignment)))
        rule.onNode(radio and hasText(stringRes(R.string.reading_align_justify))).performClick()
        assertEquals(ReadingChange.Alignment(ReadingAlignment.Justify), changes.last())
    }

    @Test
    fun each_tap_on_a_step_button_is_one_step_and_the_title_says_the_value() {
        showControls()
        rule.onNodeWithText(stringRes(R.string.reading_font_size).format(19)).assert(live)
        repeat(3) { button(R.string.reading_increase_font_size).performClick() }
        button(R.string.reading_decrease_line_height).performClick()

        val up = ReadingChange.Step(ReadingNumber.FontSize, ReadingStep.Increase)
        val down = ReadingChange.Step(ReadingNumber.LineHeight, ReadingStep.Decrease)
        assertEquals(listOf<ReadingChange>(up, up, up, down), changes)

        with(ReadingNumber.FontSize, 22, StepPlace.Between)
        rule.onNodeWithText(stringRes(R.string.reading_font_size).format(22)).assertExists()
    }

    @Test
    fun a_step_button_is_disabled_at_its_limit_and_only_there() {
        showControls()
        with(ReadingNumber.FontSize, 28, StepPlace.AtUpper)
        button(R.string.reading_increase_font_size).assertIsNotEnabled()
        button(R.string.reading_decrease_font_size).assertIsEnabled()

        with(ReadingNumber.FontSize, 14, StepPlace.AtLower)
        button(R.string.reading_increase_font_size).assertIsEnabled()
        button(R.string.reading_decrease_font_size).assertIsNotEnabled()
    }

    @Test
    @Config(qualifiers = "pt")
    fun the_line_height_has_the_decimal_mark_of_the_language() {
        showControls()
        rule.onNodeWithText("Altura da linha (1,8)").assertExists()
    }

    @Test
    fun the_captions_are_no_stop_and_the_last_row_opens_the_accessibility() {
        showControls()
        rule.onNodeWithText(stringRes(R.string.reading_theme_title)).assertDoesNotExist()
        rule.onNodeWithText(stringRes(R.string.reading_text_title)).assertDoesNotExist()

        tap(hasText(stringRes(R.string.reading_accessibility_row)))
        assertEquals(1, opened)
    }

    @Test
    fun the_sheet_steps_the_spacings_and_the_line_width_which_can_be_off() {
        showSheet()
        rule.onNode(isHeading()).assert(hasText(stringRes(R.string.reading_accessibility_title)))
        button(R.string.reading_decrease_letter_spacing).assertIsNotEnabled()
        button(R.string.reading_increase_word_spacing).assertIsNotEnabled()
        rule.onNodeWithText(stringRes(R.string.reading_line_width_off)).performScrollTo().assertIsDisplayed()
        button(R.string.reading_decrease_line_width).assertIsNotEnabled()
        button(R.string.reading_increase_line_width).performClick()
        assertEquals(
            listOf<ReadingChange>(ReadingChange.Step(ReadingNumber.LineWidth, ReadingStep.Increase)),
            changes,
        )

        with(ReadingNumber.LineWidth, 40, StepPlace.Between)
        rule.onNodeWithText(stringRes(R.string.reading_line_width).format(40)).assertExists()
        button(R.string.reading_decrease_line_width).assertIsEnabled()
    }

    @Test
    fun the_switches_say_their_state_and_move_only_with_the_values() {
        showSheet()
        val italics = switch and hasText(stringRes(R.string.reading_suppress_italics))
        tap(italics)
        tap(switch and hasText(stringRes(R.string.reading_ruler_title)))
        tap(switch and hasText(stringRes(R.string.reading_dyslexia_title)))
        assertEquals(
            listOf(
                ReadingChange.SuppressItalics(true),
                ReadingChange.Ruler(true),
                ReadingChange.DyslexiaPreset(true),
            ),
            changes,
        )

        fun toggled(state: ToggleableState) = SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, state)
        rule.onNode(italics).assert(toggled(ToggleableState.Off))

        rule.runOnIdle { values = values.copy(italicsSuppressed = true) }
        rule.onNode(italics).assert(toggled(ToggleableState.On))
    }

    @Test
    fun the_chips_say_the_values_in_use() {
        showSheet()
        val letters = stringRes(R.string.reading_chip_letters).format("5")
        val width = stringRes(R.string.reading_chip_width).format(60)
        rule.onNodeWithText(letters).assertDoesNotExist()
        rule.onNodeWithText(width).assertDoesNotExist()

        with(ReadingNumber.LetterSpacing, 5, StepPlace.Between)
        with(ReadingNumber.LineWidth, 60, StepPlace.Between)
        rule.onNodeWithText(letters).assertExists()
        rule.onNodeWithText(width).assertExists()
    }

    @Test
    fun a_notice_shows_inside_the_sheet() {
        showSheet()
        CoroutineScope(Dispatchers.Main).launch { notices.showSnackbar("not stored") }
        rule.onNodeWithText("not stored").assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt-w320dp-h640dp", fontScale = 2f)
    fun with_a_large_font_no_word_is_broken_and_every_target_is_48_dp() {
        showControls()
        ReadingTheme.entries
            .zip(
                listOf("Padrão", "Sépia", "Creme", "Alto contraste"),
            ).forEach { rule.assertWhole(it.second) }
        listOf("Tamanho da fonte (19)", "Altura da linha (1,8)", "Alinhamento").forEach(rule::assertWhole)
        listOf(R.string.reading_increase_font_size, R.string.reading_decrease_font_size).forEach { name ->
            val bounds = button(name).assertIsDisplayed().getUnclippedBoundsInRoot()
            assertTrue(bounds.height >= 48.dp && bounds.width >= 48.dp)
        }
    }

    @Test
    @Config(qualifiers = "w800dp-h1200dp")
    fun in_a_wide_sheet_the_themes_stay_side_by_side() {
        showSheet()
        val (first, second) =
            listOf(R.string.reading_theme_standard, R.string.reading_theme_sepia).map {
                rule.onNode(radio and hasText(stringRes(it))).getUnclippedBoundsInRoot()
            }
        assertEquals(4f, (second.left - first.right).value, 1f)
    }

    @Test
    fun the_controls_know_no_type_of_the_core_or_of_a_feature() {
        val main = File("src/main/kotlin/com/gatuno/designsystem/components")
        val sources =
            main.walk().filter { it.path.contains("/reading/") || it.name.startsWith("Reading") }.filter { it.isFile }
        assertTrue(sources.count() >= 5)
        sources.forEach { source ->
            assertFalse(source.name, Regex("import com\\.gatuno\\.(core|feature)").containsMatchIn(source.readText()))
        }
    }
}
