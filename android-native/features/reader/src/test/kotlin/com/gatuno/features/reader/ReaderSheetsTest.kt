package com.gatuno.features.reader

import androidx.activity.ComponentActivity
import androidx.compose.foundation.clickable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.LineWidthStepper
import com.gatuno.core.ffi.PreferencesException
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReaderValues
import com.gatuno.core.ffi.ReaderValuesListener
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.StepDirection
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ffi.Subscription
import com.gatuno.designsystem.reading.shown
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeReaderObject
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.fakes.FakeScreenObject.Command
import com.gatuno.testing.fakes.FakeSubscription
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private const val OPEN = "open the settings"
private val SAVE_ERROR = R.string.reader_settings_save_error
private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val switch = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Switch)
private val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

/** The title of a stepper, its two buttons and the number of the core they step. */
private data class Stepper(
    val number: ReaderNumber,
    val title: Int,
    val decrease: Int,
    val increase: Int,
)

private val inSettings =
    listOf(
        Stepper(
            ReaderNumber.FONT_SIZE,
            DesignR.string.reading_font_size,
            DesignR.string.reading_decrease_font_size,
            DesignR.string.reading_increase_font_size,
        ),
        Stepper(
            ReaderNumber.LINE_HEIGHT,
            DesignR.string.reading_line_height,
            DesignR.string.reading_decrease_line_height,
            DesignR.string.reading_increase_line_height,
        ),
    )
private val inAccessibility =
    listOf(
        Stepper(
            ReaderNumber.LETTER_SPACING,
            DesignR.string.reading_letter_spacing,
            DesignR.string.reading_decrease_letter_spacing,
            DesignR.string.reading_increase_letter_spacing,
        ),
        Stepper(
            ReaderNumber.WORD_SPACING,
            DesignR.string.reading_word_spacing,
            DesignR.string.reading_decrease_word_spacing,
            DesignR.string.reading_increase_word_spacing,
        ),
        Stepper(
            ReaderNumber.LINE_WIDTH,
            DesignR.string.reading_line_width,
            DesignR.string.reading_decrease_line_width,
            DesignR.string.reading_increase_line_width,
        ),
    )

private fun ReaderValues.at(
    number: ReaderNumber,
    value: Int,
    limit: StepLimit,
): ReaderValues {
    fun StepperValue.moved() = copy(value = value.toUByte(), limit = limit)
    return when (number) {
        ReaderNumber.FONT_SIZE -> copy(fontSizeDp = fontSizeDp.moved())
        ReaderNumber.LINE_HEIGHT -> copy(lineHeightTenths = lineHeightTenths.moved())
        ReaderNumber.LETTER_SPACING -> copy(letterSpacingHundredths = letterSpacingHundredths.moved())
        ReaderNumber.WORD_SPACING -> copy(wordSpacingHundredths = wordSpacingHundredths.moved())
        ReaderNumber.LINE_WIDTH -> copy(lineWidth = LineWidthStepper(LineWidth.Chars(value.toUByte()), limit))
    }
}

/**
 * The two sheets of the reader over its ViewModel and the fake preferences (`READ-C15`, `READ-C19` to
 * `READ-C22`, `READ-A3`).
 */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class ReaderSheetsTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val preferences = FakeReaderPreferences()
    private val core =
        FakeCore().also {
            it.reader = FakeReaderObject(ReaderState.Loading)
            it.preferences = preferences
        }
    private val viewModel by lazy { ReaderViewModel(core, screenInputsOf(ReaderRoute(CHAPTER))) }

    @Composable
    private fun Reader() {
        val values by viewModel.values.collectAsState()
        GatunoTheme(ThemeChoice.Light, false) {
            ReaderSheets(values?.shown(), viewModel.writes, viewModel::change) { onOpenSettings ->
                Text(OPEN, Modifier.clickable(onClick = onOpenSettings))
            }
        }
    }

    private fun openSettings() {
        rule.onNodeWithText(OPEN).performClick()
        rule.waitForIdle()
    }

    private fun showSettings() {
        rule.setContent { Reader() }
        openSettings()
    }

    private fun showAccessibility() {
        showSettings()
        tap(hasText(stringRes(DesignR.string.reading_accessibility_row)))
    }

    private fun tap(node: SemanticsMatcher) {
        rule.onNode(node).performScrollTo().performClick()
        rule.waitForIdle()
    }

    private fun become(change: ReaderValues.() -> ReaderValues) {
        preferences.script.state = preferences.script.state.change()
        rule.waitForIdle()
    }

    private fun said(text: Int) = hasText(stringRes(text))

    private fun named(text: Int) = hasContentDescription(stringRes(text))

    private fun button(name: Int) = rule.onNodeWithContentDescription(stringRes(name)).performScrollTo()

    private fun assertOpen(title: Int) = rule.onNode(isHeading()).assert(said(title)).assertIsDisplayed()

    private fun back() {
        rule
            .onNode(
                SemanticsMatcher.keyIsDefined(SemanticsActions.Dismiss),
            ).performSemanticsAction(SemanticsActions.Dismiss)
        rule.waitForIdle()
    }

    @Test
    fun `no sheet is open until it is asked for, and none without the values`() {
        core.preferences =
            object : FakeReaderPreferences() {
                override fun subscribeReaderValues(listener: ReaderValuesListener): Subscription = FakeSubscription()
            }
        showSettings()
        rule.onNode(isHeading()).assertDoesNotExist()
    }

    @Test
    fun `each choice of the settings sheet is written`() {
        rule.setContent { Reader() }
        rule.onNode(isHeading()).assertDoesNotExist()
        openSettings()
        assertOpen(R.string.reader_reading_settings_title)

        tap(radio and said(DesignR.string.reading_theme_sepia))
        tap(named(DesignR.string.reading_font_family))
        rule.onNode(radio and said(DesignR.string.reading_font_atkinson)).performClick()
        rule.waitForIdle()
        tap(named(DesignR.string.reading_alignment))
        rule.onNode(radio and said(DesignR.string.reading_align_justify)).performClick()
        rule.waitForIdle()
        assertEquals(
            listOf(
                Command("setReaderTheme", listOf(ReaderTheme.SEPIA)),
                Command("setFontFamily", listOf(ReaderFontFamily.ATKINSON)),
                Command("setTextAlignment", listOf(ReaderTextAlignment.JUSTIFY)),
            ),
            preferences.script.commands,
        )
    }

    @Test
    fun `a choice of the settings sheet shows when it is stored`() {
        showSettings()
        tap(radio and said(DesignR.string.reading_theme_sepia))
        rule.onNode(radio and said(DesignR.string.reading_theme_standard)).assertIsSelected()

        become {
            copy(
                theme = ReaderTheme.SEPIA,
                fontFamily = ReaderFontFamily.ATKINSON,
                alignment = ReaderTextAlignment.JUSTIFY,
            )
        }
        rule.onNode(radio and said(DesignR.string.reading_theme_sepia)).assertIsSelected()

        fun state(text: Int) = SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(text))
        rule.onNode(named(DesignR.string.reading_font_family)).assert(state(DesignR.string.reading_font_atkinson))
        rule.onNode(named(DesignR.string.reading_alignment)).assert(state(DesignR.string.reading_align_justify))
    }

    @Test
    fun `the steppers of the settings sheet step and stop at the limits of the core`() {
        showSettings()
        assertSteppers(inSettings)
    }

    @Test
    fun `the steppers of the accessibility sheet step and stop at the limits of the core`() {
        showAccessibility()
        assertSteppers(inAccessibility)
    }

    private fun assertSteppers(steppers: List<Stepper>) {
        for (stepper in steppers) {
            become { at(stepper.number, MIDDLE, StepLimit.BETWEEN) }
            button(stepper.decrease).assertIsEnabled().performClick()
            button(stepper.increase).assertIsEnabled().performClick()
            rule.waitForIdle()
            val steps = listOf(StepDirection.DECREASE, StepDirection.INCREASE)
            assertEquals(
                steps.map { Command("stepReaderNumber", listOf(stepper.number, it)) },
                preferences.script.commands.takeLast(2),
            )
            val value: Any = if (stepper.number == ReaderNumber.LINE_HEIGHT) "5.0" else MIDDLE
            rule.onNodeWithText(stringRes(stepper.title).format(value)).assert(live)

            become { at(stepper.number, MIDDLE, StepLimit.AT_UPPER) }
            button(stepper.increase).assertIsNotEnabled()
            button(stepper.decrease).assertIsEnabled()

            become { at(stepper.number, MIDDLE, StepLimit.AT_LOWER) }
            button(stepper.increase).assertIsEnabled()
            button(stepper.decrease).assertIsNotEnabled()
        }
    }

    /** The core tells what is under the lowest width: the sheet only asks for the step. */
    @Test
    fun `one step under the lowest line width turns the limit off`() {
        showAccessibility()
        become { at(ReaderNumber.LINE_WIDTH, LOWEST_WIDTH, StepLimit.BETWEEN) }
        preferences.script.answer("stepReaderNumber") {
            preferences.script.state =
                preferences.script.state.copy(lineWidth = LineWidthStepper(LineWidth.Off, StepLimit.AT_LOWER))
        }
        button(DesignR.string.reading_decrease_line_width).performClick()
        rule.waitForIdle()

        rule.onNodeWithText(stringRes(DesignR.string.reading_line_width_off)).assert(live)
        button(DesignR.string.reading_decrease_line_width).assertIsNotEnabled()
        button(DesignR.string.reading_increase_line_width).assertIsEnabled()
    }

    @Test
    fun `the switches of the accessibility sheet are written and move when it is stored`() {
        showAccessibility()
        val italics = switch and said(DesignR.string.reading_suppress_italics)
        val ruler = switch and said(DesignR.string.reading_ruler_title)
        tap(italics)
        tap(ruler)
        become { copy(italics = Italics.SUPPRESSED) }
        rule.onNode(italics).assert(toggled(ToggleableState.On))
        rule.onNode(ruler).assert(toggled(ToggleableState.Off))
        tap(italics)

        assertEquals(
            listOf(
                Command("setItalics", listOf(Italics.SUPPRESSED)),
                Command("setReadingRuler", listOf(ReadingRuler.ENABLED)),
                Command("setItalics", listOf(Italics.SHOWN)),
            ),
            preferences.script.commands,
        )
    }

    private fun toggled(state: ToggleableState) =
        SemanticsMatcher.expectValue(SemanticsProperties.ToggleableState, state)

    private fun ReaderValues.withThePreset() =
        copy(
            theme = ReaderTheme.CREAM,
            fontFamily = ReaderFontFamily.LEXEND,
            italics = Italics.SUPPRESSED,
            dyslexiaPreset = DyslexiaPreset.ENABLED,
        ).at(ReaderNumber.LETTER_SPACING, LETTERS, StepLimit.BETWEEN)

    @Test
    fun `the dyslexia switch applies and restores through the core, and the chips follow`() {
        showAccessibility()
        val before = preferences.script.state
        val dyslexia = switch and said(DesignR.string.reading_dyslexia_title)
        val lexend = stringRes(DesignR.string.reading_chip_font).format("Lexend")
        val letters = stringRes(DesignR.string.reading_chip_letters).format(LETTERS)

        preferences.script.answer("setDyslexiaPreset") { preferences.script.state = before.withThePreset() }
        tap(dyslexia)
        rule.onNode(dyslexia).assert(toggled(ToggleableState.On))
        rule.onNodeWithText(lexend).assertExists()
        rule.onNodeWithText(letters).assertExists()
        rule.onNode(radio and said(DesignR.string.reading_theme_cream)).assertIsSelected()

        preferences.script.answer("setDyslexiaPreset") { preferences.script.state = before }
        tap(dyslexia)
        rule.onNode(dyslexia).assert(toggled(ToggleableState.Off))
        rule.onNodeWithText(lexend).assertDoesNotExist()
        rule.onNodeWithText(letters).assertDoesNotExist()
        assertEquals(
            listOf(DyslexiaPreset.ENABLED, DyslexiaPreset.DISABLED).map { Command("setDyslexiaPreset", listOf(it)) },
            preferences.script.commands,
        )
    }

    @Test
    fun `a failed write is said in the settings sheet and the previous value stays`() {
        preferences.script.answer("setReaderTheme") { throw PreferencesException.FileWrite() }
        showSettings()
        tap(radio and said(DesignR.string.reading_theme_sepia))

        rule.onNodeWithText(stringRes(SAVE_ERROR)).assertIsDisplayed()
        rule.onNode(radio and said(DesignR.string.reading_theme_standard)).assertIsSelected()
    }

    @Test
    fun `a write the core refuses is said in the accessibility sheet and the switch stays`() {
        preferences.script.answer("setDyslexiaPreset") {
            throw PreferencesException.Shared(ErrorCode.ChangingServer())
        }
        showAccessibility()
        val dyslexia = switch and said(DesignR.string.reading_dyslexia_title)
        tap(dyslexia)

        rule.onNodeWithText(stringRes(SAVE_ERROR)).assertIsDisplayed()
        rule.onNode(dyslexia).assert(toggled(ToggleableState.Off))
    }

    @Test
    fun `closing the accessibility sheet goes back to the settings sheet, and that one to the reader`() {
        showAccessibility()
        assertOpen(DesignR.string.reading_accessibility_title)
        back()
        assertOpen(R.string.reader_reading_settings_title)
        back()
        rule.onNode(isHeading()).assertDoesNotExist()
    }

    @Test
    fun `the open sheet survives a recreation`() {
        val restoration = StateRestorationTester(rule)
        restoration.setContent { Reader() }
        openSettings()
        tap(said(DesignR.string.reading_accessibility_row))
        restoration.emulateSavedInstanceStateRestore()
        assertOpen(DesignR.string.reading_accessibility_title)
    }

    /** The cover of the app lock is in the window of the app, under that of a sheet. */
    @Test
    fun `a sheet is not drawn while the screen is held back`() {
        val entry =
            object : LifecycleOwner {
                override val lifecycle = LifecycleRegistry(this)
            }
        entry.lifecycle.currentState = Lifecycle.State.RESUMED
        rule.setContent { CompositionLocalProvider(LocalLifecycleOwner provides entry) { Reader() } }
        openSettings()
        assertOpen(R.string.reader_reading_settings_title)

        rule.runOnIdle { entry.lifecycle.currentState = Lifecycle.State.CREATED }
        rule.onNode(isHeading()).assertDoesNotExist()

        rule.runOnIdle { entry.lifecycle.currentState = Lifecycle.State.RESUMED }
        assertOpen(R.string.reader_reading_settings_title)
    }

    @Test
    @Config(qualifiers = "w390dp-h400dp")
    fun `the title stays while the values scroll`() {
        showAccessibility()
        rule.onNode(switch and said(DesignR.string.reading_ruler_title)).performScrollTo().assertIsDisplayed()
        assertOpen(DesignR.string.reading_accessibility_title)
    }

    @Test
    fun `everything that can be tapped has a label`() {
        showSettings()
        assertLabelled()
        tap(said(DesignR.string.reading_accessibility_row))
        assertLabelled()
    }

    private fun assertLabelled() {
        val nodes = rule.onAllNodes(hasClickAction()).fetchSemanticsNodes()
        assertTrue(nodes.size > inSettings.size)
        nodes.forEach { node ->
            val config = node.config
            val texts = config.getOrElse(SemanticsProperties.Text) { emptyList() }.map { it.text }
            val names = config.getOrElse(SemanticsProperties.ContentDescription) { emptyList() }
            assertTrue("$config", (texts + names).any { it.isNotBlank() })
        }
    }

    @Test
    @Config(qualifiers = "pt-w390dp-h844dp")
    fun `the sheets are in Portuguese`() {
        preferences.script.answer("setReaderTheme") { throw PreferencesException.FileWrite() }
        showSettings()
        rule.onNode(isHeading()).assert(hasText("Ajustes de leitura"))
        tap(radio and hasText("Sépia"))
        rule.onNodeWithText("Não foi possível salvar. O valor anterior voltou.").assertIsDisplayed()
        tap(hasText("Acessibilidade de leitura"))
        rule.onNode(isHeading()).assert(hasText("Acessibilidade"))
    }

    private companion object {
        const val MIDDLE = 50
        const val LOWEST_WIDTH = 40
        const val LETTERS = 5
    }
}
