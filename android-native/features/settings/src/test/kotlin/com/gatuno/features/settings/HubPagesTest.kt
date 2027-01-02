package com.gatuno.features.settings

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.AppTheme
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DiagnosticsScreen
import com.gatuno.core.ffi.DyslexiaPreset
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.Italics
import com.gatuno.core.ffi.LineWidth
import com.gatuno.core.ffi.LineWidthStepper
import com.gatuno.core.ffi.ReaderFontFamily
import com.gatuno.core.ffi.ReaderNumber
import com.gatuno.core.ffi.ReaderTextAlignment
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReadingRuler
import com.gatuno.core.ffi.SettingsHubScreen
import com.gatuno.core.ffi.SettingsHubState
import com.gatuno.core.ffi.SettingsWriteException
import com.gatuno.core.ffi.StepDirection
import com.gatuno.core.ffi.StepLimit
import com.gatuno.designsystem.components.molecules.reading.ReadingAlignment
import com.gatuno.designsystem.components.molecules.reading.ReadingChange
import com.gatuno.designsystem.components.molecules.reading.ReadingFont
import com.gatuno.designsystem.components.molecules.reading.ReadingNumber
import com.gatuno.designsystem.components.molecules.reading.ReadingStep
import com.gatuno.designsystem.components.molecules.reading.ReadingTheme
import com.gatuno.designsystem.components.molecules.reading.StepPlace
import com.gatuno.designsystem.components.molecules.reading.SteppedValue
import com.gatuno.designsystem.reading.shown
import com.gatuno.designsystem.setting.FailedSetting
import com.gatuno.designsystem.setting.SettingWrites
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.Navigator
import com.gatuno.featureapi.PanePlacement
import com.gatuno.featureapi.ScreenContext
import com.gatuno.featureapi.route.AppearanceRoute
import com.gatuno.featureapi.route.ReadingRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeDiagnosticsScreen
import com.gatuno.testing.fakes.FakeScreenObject.Command
import com.gatuno.testing.fakes.FakeSettings
import com.gatuno.testing.fakes.FakeSettingsHubScreen
import com.gatuno.testing.fakes.settingsHub
import com.gatuno.testing.stringRes
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val radio = SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.RadioButton)
private val THEME_ERROR = R.string.settings_theme_save_error
private val SAVE_ERROR = R.string.settings_save_error

/** The appearance and the reading page over the fake hub object (`SET-C1`, `SET-C4`, `SET-A1`, `SET-A2`, `SET-G3`). */
@RunWith(RobolectricTestRunner::class)
class HubPagesTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val screen = FakeSettingsHubScreen()
    private val core =
        FakeCore().apply {
            settings =
                object : FakeSettings() {
                    override fun openHub(): SettingsHubScreen = screen

                    override fun openDiagnostics(): DiagnosticsScreen = FakeDiagnosticsScreen()
                }
        }

    @Composable
    private fun Page(
        destination: Destination,
        pane: PanePlacement,
    ) {
        val page = checkNotNull(SettingsFeature().screen(destination))
        GatunoTheme(ThemeChoice.Light, false) {
            NavHost(rememberNavController(), startDestination = AppearanceRoute) {
                composable<AppearanceRoute> { page(ScreenContext(core, navigator = Navigator.None, pane = pane)) }
            }
        }
    }

    private fun show(
        destination: Destination,
        pane: PanePlacement = PanePlacement.Page,
    ) {
        rule.setContent { Page(destination, pane) }
        rule.waitForIdle()
    }

    private fun become(change: SettingsHubState.() -> SettingsHubState) {
        screen.script.state = screen.script.state.change()
        rule.waitForIdle()
    }

    private fun tap(node: SemanticsMatcher) {
        rule.onNode(node).performScrollTo().performClick()
        rule.waitForIdle()
    }

    private fun theme(name: Int) = radio and hasText(stringRes(name))

    private fun refuse(command: String) = screen.script.answer(command) { throw SettingsWriteException.NotWritten() }

    @Test
    fun `each of the six themes is written, and the choice shows when it is stored`() {
        show(Destination.Appearance)
        rule.onAllNodes(radio).assertCountEquals(6)
        rule.onNode(theme(R.string.settings_settings_theme_system)).assertIsSelected()
        val names =
            listOf(
                R.string.settings_settings_theme_system,
                R.string.settings_settings_theme_light,
                R.string.settings_settings_theme_dark,
                R.string.settings_settings_theme_true_dark,
                R.string.settings_settings_theme_dracula,
                R.string.settings_settings_theme_slate,
            )
        names.forEach { tap(theme(it)) }

        assertEquals(AppTheme.entries.map { Command("setTheme", listOf(it)) }, screen.script.commands)
        rule.onNode(theme(R.string.settings_settings_theme_system)).assertIsSelected()
        become { copy(theme = AppTheme.SLATE) }
        rule.onNode(theme(R.string.settings_settings_theme_slate)).assertIsSelected()
    }

    @Test
    fun `a failed theme write is said and the previous theme stays chosen`() {
        refuse("setTheme")
        show(Destination.Appearance)
        tap(theme(R.string.settings_settings_theme_dracula))

        rule.onNodeWithText(stringRes(THEME_ERROR)).assertIsDisplayed()
        rule.onNode(theme(R.string.settings_settings_theme_system)).assertIsSelected()

        // A try that works takes the message back.
        screen.script.answer("setTheme") {}
        tap(theme(R.string.settings_settings_theme_dracula))
        rule.onNodeWithText(stringRes(THEME_ERROR)).assertDoesNotExist()
    }

    @Test
    fun `a write the core refuses is said too`() {
        screen.script.answer("setTheme") { throw SettingsWriteException.Shared(ErrorCode.Transient()) }
        show(Destination.Appearance)
        tap(theme(R.string.settings_settings_theme_light))
        rule.onNodeWithText(stringRes(THEME_ERROR)).assertIsDisplayed()
    }

    @Test
    fun `an earlier write that fails says nothing when a later one of the setting is on its way`() =
        runBlocking {
            val writes = SettingWrites()
            writes.run("theme") {
                writes.run("theme") {}
                throw SettingsWriteException.NotWritten()
            }
            assertNull(writes.failure.value)

            writes.run("theme") {
                writes.run("font") {}
                throw SettingsWriteException.NotWritten()
            }
            assertEquals(FailedSetting("theme", 3), writes.failure.value)
        }

    @Test
    fun `the page has one heading, no caption to stop at, and says what system does`() {
        show(Destination.Appearance)
        rule.onNode(isHeading()).assert(hasText(stringRes(R.string.settings_hub_appearance)))
        rule.onNode(hasText(stringRes(R.string.settings_settings_theme_title))).assertDoesNotExist()
        rule.onNode(hasContentDescription(stringRes(R.string.settings_settings_theme_title))).assertExists()
        rule.onNodeWithText(stringRes(R.string.settings_theme_note)).performScrollTo().assertIsDisplayed()
    }

    @Test
    fun `the settings list and each of its pages draw the page of their destination`() {
        val titles =
            mapOf(
                Destination.SettingsHub to R.string.settings_hub_title,
                Destination.Appearance to R.string.settings_hub_appearance,
                Destination.Reading to R.string.settings_settings_reading_section,
                Destination.About to R.string.settings_about_title,
            )
        var shown: Destination by mutableStateOf(Destination.SettingsHub)
        rule.setContent { key(shown) { Page(shown, PanePlacement.Page) } }
        titles.forEach { (destination, title) ->
            rule.runOnIdle { shown = destination }
            rule.onNode(isHeading()).assert(hasText(stringRes(title)))
        }
    }

    @Test
    @Config(qualifiers = "w1000dp-h800dp")
    fun `in the detail pane the heading is in the page`() {
        show(Destination.Reading, PanePlacement.DetailPane)
        rule.onNode(isHeading()).assert(hasText(stringRes(R.string.settings_settings_reading_section)))
        rule.onNodeWithContentDescription(stringRes(DesignR.string.page_back)).assertDoesNotExist()
    }

    @Test
    fun `the reading page shows the values of the core, its limits too`() {
        val reader = settingsHub().reader
        val changed =
            reader.copy(
                theme = ReaderTheme.SEPIA,
                fontFamily = ReaderFontFamily.LEXEND,
                alignment = ReaderTextAlignment.JUSTIFY,
                italics = Italics.SUPPRESSED,
                readingRuler = ReadingRuler.ENABLED,
                dyslexiaPreset = DyslexiaPreset.ENABLED,
                fontSizeDp = reader.fontSizeDp.copy(value = 28u, limit = StepLimit.AT_UPPER),
                lineWidth = LineWidthStepper(LineWidth.Chars(60u), StepLimit.BETWEEN),
            )
        val shown = changed.shown()

        assertEquals(ReadingTheme.Sepia, shown.theme)
        assertEquals(ReadingFont.Lexend, shown.font)
        assertEquals(ReadingAlignment.Justify, shown.alignment)
        assertEquals(SteppedValue(28, StepPlace.AtUpper), shown.number(ReadingNumber.FontSize))
        assertEquals(SteppedValue(60, StepPlace.Between), shown.number(ReadingNumber.LineWidth))
        assertEquals(listOf(true, true, true), listOf(shown.italicsSuppressed, shown.rulerOn, shown.dyslexiaPresetOn))
        assertEquals(SteppedValue(null, StepPlace.AtLower), reader.shown().number(ReadingNumber.LineWidth))
    }

    @Test
    fun `each change of the reading controls is the command of its value`() =
        runBlocking {
            ReadingTheme.entries.forEach { screen.store(ReadingChange.Theme(it)) }
            ReadingFont.entries.forEach { screen.store(ReadingChange.Font(it)) }
            ReadingAlignment.entries.forEach { screen.store(ReadingChange.Alignment(it)) }
            ReadingNumber.entries.forEach { screen.store(ReadingChange.Step(it, ReadingStep.Increase)) }
            screen.store(ReadingChange.Step(ReadingNumber.FontSize, ReadingStep.Decrease))
            screen.store(ReadingChange.SuppressItalics(true))
            screen.store(ReadingChange.Ruler(true))
            screen.store(ReadingChange.DyslexiaPreset(false))

            val steps = ReaderNumber.entries.map { Command("stepReaderNumber", listOf(it, StepDirection.INCREASE)) }
            val expected =
                ReaderTheme.entries.map { Command("setReaderTheme", listOf(it)) } +
                    ReaderFontFamily.entries.map { Command("setFontFamily", listOf(it)) } +
                    ReaderTextAlignment.entries.map { Command("setTextAlignment", listOf(it)) } + steps +
                    Command("stepReaderNumber", listOf(ReaderNumber.FONT_SIZE, StepDirection.DECREASE)) +
                    Command("setItalics", listOf(Italics.SUPPRESSED)) +
                    Command("setReadingRuler", listOf(ReadingRuler.ENABLED)) +
                    Command("setDyslexiaPreset", listOf(DyslexiaPreset.DISABLED))
            assertEquals(expected, screen.script.commands)
        }

    @Test
    fun `a failed reading write is said on the page, and in the sheet while it is open`() {
        refuse("setReaderTheme")
        refuse("setReadingRuler")
        show(Destination.Reading)
        tap(theme(DesignR.string.reading_theme_sepia))
        rule.onNodeWithText(stringRes(SAVE_ERROR)).assertIsDisplayed()
        rule.onNode(theme(DesignR.string.reading_theme_standard)).assertIsSelected()
        rule.mainClock.advanceTimeBy(SNACKBAR_GONE)
        rule.onNodeWithText(stringRes(SAVE_ERROR)).assertDoesNotExist()

        tap(hasText(stringRes(DesignR.string.reading_accessibility_row)))
        tap(hasText(stringRes(DesignR.string.reading_ruler_title)) and row(DesignR.string.reading_ruler_title))
        rule.onNodeWithText(stringRes(SAVE_ERROR)).assertIsDisplayed()
    }

    @Test
    fun `the open sheet survives a recreation`() {
        val restoration = StateRestorationTester(rule)
        restoration.setContent { Page(Destination.Reading, PanePlacement.Page) }
        tap(hasText(stringRes(DesignR.string.reading_accessibility_row)))
        restoration.emulateSavedInstanceStateRestore()
        rule.onNodeWithText(stringRes(DesignR.string.reading_accessibility_title)).assertIsDisplayed()
    }

    @Test
    fun `the ViewModels close their objects`() {
        val appearance = FakeSettingsHubScreen()
        val reading = FakeSettingsHubScreen()
        val opened = ArrayDeque(listOf(appearance, reading))
        core.settings =
            object : FakeSettings() {
                override fun openHub(): SettingsHubScreen = opened.removeFirst()
            }
        assertClosesItsHandles(AppearanceViewModel(core, screenInputsOf(AppearanceRoute)), appearance.script)
        assertClosesItsHandles(ReadingViewModel(core, screenInputsOf(ReadingRoute)), reading.script)
    }

    private companion object {
        const val SNACKBAR_GONE = 10_000L
    }
}
