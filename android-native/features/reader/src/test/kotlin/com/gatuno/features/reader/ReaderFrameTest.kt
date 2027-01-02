package com.gatuno.features.reader

import android.app.Activity
import androidx.compose.foundation.shape.CutCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.DeviceConfigurationOverride
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteraction
import androidx.compose.ui.test.WindowInsets
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.Insets
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsCompat.Type
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNotReady
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ReaderPalette
import com.gatuno.designsystem.theme.ReaderPalettes
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.featureapi.window.SystemBarBackgrounds
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

@RunWith(RobolectricTestRunner::class)
class ReaderFrameTest {
    @get:Rule
    val rule = createComposeRule()

    private var retries = 0
    private var backs = 0
    private var state by mutableStateOf<ReaderState>(ReaderState.Loading)
    private var theme by mutableStateOf<ReaderTheme?>(null)
    private var appTheme by mutableStateOf(ThemeChoice.Light)
    private var appColors: ColorScheme? = null
    private var asked: Color? = null

    private val slots =
        ReaderSlots(
            image = { _, _ -> Text("image", Modifier.testTag("slot-image")) },
            text = { _, _ -> Text("text", Modifier.testTag("slot-text")) },
            document = { _, _ -> Text("document", Modifier.testTag("slot-document")) },
        )

    private fun show(first: ReaderState) {
        state = first
        rule.setContent {
            asked = SystemBarBackgrounds.of((LocalContext.current as Activity).window)
            GatunoTheme(appTheme, false) {
                appColors = MaterialTheme.colorScheme
                ReaderFrame(state, theme, ReaderActions({ retries++ }, { backs++ }), slots)
            }
        }
    }

    private val retry get() = stringRes(DesignR.string.error_retry)
    private val back get() = stringRes(DesignR.string.error_back)

    @Test
    fun loading_shows_a_spinner_and_no_action() {
        show(ReaderState.Loading)

        rule.onNodeWithContentDescription(stringRes(DesignR.string.common_loading)).assertIsDisplayed()
        rule.onNodeWithText(retry).assertDoesNotExist()
        rule.onNodeWithText(back).assertDoesNotExist()
    }

    @Test
    fun a_failure_shows_the_message_of_its_code_with_retry_and_back() {
        show(ReaderState.Failed(ErrorCode.NotFound()))

        rule.onNodeWithText("This chapter could not be loaded.").assertIsDisplayed()
        rule.onNodeWithText(stringRes(DesignR.string.error_code_not_found)).assertIsDisplayed()
        val sentence = rule.onNodeWithText("This chapter could not be loaded.").getBoundsInRoot()
        val reason = rule.onNodeWithText(stringRes(DesignR.string.error_code_not_found)).getBoundsInRoot()
        assertTrue("the reason is under the sentence", reason.top >= sentence.bottom)
        rule.onNodeWithText(retry).performClick()
        rule.onNodeWithText(back).performClick()
        assertEquals(1, retries)
        assertEquals(1, backs)
    }

    @Test
    fun a_failure_that_says_no_more_than_that_something_went_wrong_has_no_reason_under_it() {
        show(ReaderState.Failed(ErrorCode.Transient()))

        rule.onNodeWithText("This chapter could not be loaded.").assertIsDisplayed()
        rule.onNodeWithText(stringRes(DesignR.string.error_code_transient)).assertDoesNotExist()
    }

    @Test
    @Config(qualifiers = "pt")
    fun the_sentence_of_a_failure_is_the_frame_s_in_portuguese() {
        show(ReaderState.Failed(ErrorCode.NotFound()))

        rule.onNodeWithText("Não foi possível carregar este capítulo.").assertIsDisplayed()
    }

    @Test
    fun processing_and_processing_failed_each_show_their_own_message() {
        show(ReaderState.NotReady(ReaderNotReady.PROCESSING))
        rule.onNodeWithText(stringRes(R.string.reader_load_processing)).assertIsDisplayed()
        rule.onNodeWithText(retry).assertIsDisplayed()
        rule.onNodeWithText(back).assertIsDisplayed()

        state = ReaderState.NotReady(ReaderNotReady.PROCESSING_FAILED)
        rule.waitForIdle()

        rule.onNodeWithText(stringRes(R.string.reader_load_processing_failed)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.reader_load_processing)).assertDoesNotExist()
    }

    @Test
    fun offline_shows_the_offline_view_with_retry_and_a_back_arrow_not_the_error_view() {
        show(ReaderState.Offline(stillOffline = 0u))

        rule.onNodeWithText(stringRes(DesignR.string.offline_empty_title)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(DesignR.string.error_message)).assertDoesNotExist()
        rule.onNodeWithText(retry).performClick()
        rule.onNodeWithContentDescription(back).performClick()
        assertEquals(1, retries)
        assertEquals(1, backs)
    }

    /**
     * The arrow takes the focus of a screen reader as the view appears, and a live region is lost to
     * that. A pane is announced when it appears, so the error view must not be one with the same name.
     * A live region beside it is often spoken before it, so the pane says the message too.
     */
    @Test
    fun the_offline_view_that_replaces_the_error_view_appears_as_a_pane_that_says_the_title_and_then_the_message() {
        val title = stringRes(DesignR.string.offline_empty_title)
        val message = stringRes(DesignR.string.offline_empty_message)
        val pane = SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, "$title. $message")
        show(ReaderState.Failed(ErrorCode.NotFound()))
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.PaneTitle)).assertDoesNotExist()

        state = ReaderState.Offline(stillOffline = 0u)
        rule.waitForIdle()

        rule.onNode(pane).assertIsDisplayed()
        rule.onNode(pane and hasAnyDescendant(hasContentDescription(back))).assertExists()
        // Once: neither text is announced a second time, or before the pane.
        val silent = SemanticsMatcher.keyNotDefined(SemanticsProperties.LiveRegion)
        rule.onNodeWithText(title).assert(silent)
        rule.onNodeWithText(message).assert(silent)
    }

    @Test
    fun still_offline_is_a_polite_live_region_that_keeps_its_space_when_empty() {
        show(ReaderState.Offline(stillOffline = 0u))
        val stillOffline = stringRes(R.string.reader_reading_still_offline)
        val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

        rule.onNodeWithText(stillOffline).assertDoesNotExist()
        rule.onNode(live).assertHeightIsAtLeast(1.dp)

        state = ReaderState.Offline(stillOffline = 1u)
        rule.waitForIdle()

        rule.onNodeWithText(stillOffline).assert(live)
    }

    /** The text does not change on a second failed try, so only a new node is announced again. */
    @Test
    fun each_failed_try_is_a_new_live_region_node() {
        show(ReaderState.Offline(stillOffline = 1u))
        val stillOffline = stringRes(R.string.reader_reading_still_offline)
        val first = rule.onNodeWithText(stillOffline).fetchSemanticsNode().id

        state = ReaderState.Offline(stillOffline = 2u)
        rule.waitForIdle()

        val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        val second =
            rule
                .onNodeWithText(stillOffline)
                .assert(live)
                .fetchSemanticsNode()
                .id
        assertNotEquals(first, second)
    }

    @Test
    fun a_loaded_chapter_shows_only_the_slot_of_its_content_type() {
        show(ReaderState.Loaded(chapter(ReaderContentType.IMAGE)))
        rule.onNodeWithTag("slot-image").assertIsDisplayed()
        rule.onNode(hasTestTag("slot-text")).assertDoesNotExist()
        rule.onNode(hasTestTag("slot-document")).assertDoesNotExist()
        rule.onNodeWithText(retry).assertDoesNotExist()

        state = ReaderState.Loaded(chapter(ReaderContentType.TEXT))
        rule.waitForIdle()
        rule.onNodeWithTag("slot-text").assertIsDisplayed()
        rule.onNode(hasTestTag("slot-image")).assertDoesNotExist()

        state = ReaderState.Loaded(chapter(ReaderContentType.DOCUMENT))
        rule.waitForIdle()
        rule.onNodeWithTag("slot-document").assertIsDisplayed()
        rule.onNode(hasTestTag("slot-text")).assertDoesNotExist()
    }

    /** The colour the text of [node] is laid out and drawn with. */
    private fun drawnColor(node: SemanticsNodeInteraction): Color {
        val results = mutableListOf<TextLayoutResult>()
        node.performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(results) }
        return results
            .single()
            .layoutInput.style.color
    }

    /** The three palettes that do not depend on the app theme. */
    private val fixed =
        mapOf(
            ReaderTheme.SEPIA to ReaderPalettes.Sepia,
            ReaderTheme.CREAM to ReaderPalettes.Creme,
            ReaderTheme.HIGH_CONTRAST to ReaderPalettes.AltoContraste,
        )

    /** Goes through the app themes and, in each, the reader themes, with the reader open. */
    private fun inEveryTheme(check: (name: String, text: Color, background: Color) -> Unit) {
        for (app in ThemeChoice.entries) {
            appTheme = app
            for (next in listOf(null) + ReaderTheme.entries) {
                theme = next
                rule.waitForIdle()
                val colors = checkNotNull(appColors)
                val palette = fixed[next]
                check("$next in $app", palette?.text ?: colors.onSurface, palette?.background ?: colors.background)
            }
        }
    }

    private fun assertFollowsEveryTheme(text: String) =
        inEveryTheme { name, expected, _ ->
            assertEquals(name, expected, drawnColor(rule.onNodeWithText(text)))
        }

    @Test
    fun a_change_of_the_reader_theme_changes_the_colour_of_the_error_on_screen() {
        show(ReaderState.Failed(ErrorCode.NotFound()))

        assertFollowsEveryTheme(stringRes(R.string.reader_load_failed))
    }

    /** The title takes the content colour, which is also the one the back arrow beside it takes. */
    @Test
    fun a_change_of_the_reader_theme_changes_the_colour_of_the_offline_view_on_screen() {
        show(ReaderState.Offline(stillOffline = 0u))

        assertFollowsEveryTheme(stringRes(DesignR.string.offline_empty_title))
    }

    @Test
    fun the_reader_asks_for_the_system_bars_with_the_background_of_its_theme() {
        show(ReaderState.Loading)

        inEveryTheme { name, _, expected -> assertEquals(name, expected, asked) }
    }

    @Test
    fun the_reader_theme_keeps_the_shapes_and_the_typography_of_the_app_theme() {
        val appShapes = Shapes(small = CutCornerShape(3.dp))
        val appTypography = Typography(bodyMedium = TextStyle(fontSize = 31.sp))
        var shapes: Shapes? = null
        var typography: Typography? = null
        val probe =
            ReaderSlots(image = { _, _ ->
                shapes = MaterialTheme.shapes
                typography = MaterialTheme.typography
            })
        rule.setContent {
            MaterialTheme(shapes = appShapes, typography = appTypography) {
                ReaderFrame(
                    ReaderState.Loaded(chapter(ReaderContentType.IMAGE)),
                    ReaderTheme.SEPIA,
                    ReaderActions({}, {}),
                    probe,
                )
            }
        }
        rule.waitForIdle()

        assertEquals(appShapes, shapes)
        assertEquals(appTypography, typography)
    }

    @Test
    fun every_reader_theme_has_its_own_palette() {
        var palettes = emptyList<ReaderPalette>()
        rule.setContent { palettes = ReaderTheme.entries.map { it.palette() } }
        rule.waitForIdle()

        assertEquals(palettes.size, palettes.toSet().size)
    }

    // The system bars and a cutout, in landscape

    /** Shows [first] with the cutout at the left and the bar of 3-button navigation at the right. */
    private fun showInLandscape(first: ReaderState) {
        val insets =
            WindowInsetsCompat
                .Builder()
                .setInsets(Type.statusBars(), Insets.of(0, STATUS_PX, 0, 0))
                .setInsets(Type.displayCutout(), Insets.of(CUTOUT_PX, 0, 0, 0))
                .setInsets(Type.navigationBars(), Insets.of(0, 0, BUTTONS_PX, 0))
                .build()
        state = first
        rule.setContent {
            DeviceConfigurationOverride(DeviceConfigurationOverride.WindowInsets(insets)) {
                GatunoTheme(ThemeChoice.Light, false) {
                    val real = ReaderSlots(document = { shown, _ -> DocumentPlaceholder(shown, { backs++ }) })
                    ReaderFrame(state, theme, ReaderActions({ retries++ }, { backs++ }), real)
                }
            }
        }
    }

    /** At this density a pixel is a dp. The message scrolls, so its viewport is what must be clear. */
    private fun assertMessageIsClear() {
        val scrolls = SemanticsMatcher.keyIsDefined(SemanticsProperties.VerticalScrollAxisRange)
        val area = rule.onNode(scrolls).getBoundsInRoot()
        assertTrue("under the cutout: $area", area.left >= CUTOUT_PX.dp)
        assertTrue("under the status bar: $area", area.top >= STATUS_PX.dp)
        assertTrue("under the buttons: $area", area.right <= (WIDTH_PX - BUTTONS_PX).dp)
    }

    @Test
    @Config(qualifiers = NARROW_LANDSCAPE)
    fun the_offline_view_and_its_back_arrow_are_clear_of_the_bars_and_the_cutout() {
        showInLandscape(ReaderState.Offline(stillOffline = 0u))

        val arrow = rule.onNodeWithContentDescription(back).getBoundsInRoot()
        assertTrue("under the cutout: $arrow", arrow.left >= CUTOUT_PX.dp)
        assertTrue("under the status bar: $arrow", arrow.top >= STATUS_PX.dp)
        assertMessageIsClear()
    }

    @Test
    @Config(qualifiers = NARROW_LANDSCAPE)
    fun the_error_view_is_clear_of_the_bars_and_the_cutout() {
        showInLandscape(ReaderState.Failed(ErrorCode.NotFound()))

        assertMessageIsClear()
    }

    @Test
    @Config(qualifiers = NARROW_LANDSCAPE)
    fun the_document_placeholder_is_clear_of_the_bars_and_the_cutout() {
        showInLandscape(ReaderState.Loaded(chapter(ReaderContentType.DOCUMENT)))

        assertMessageIsClear()
    }

    private companion object {
        /** Narrow enough for the message to fill the width, short enough for it to scroll. */
        const val NARROW_LANDSCAPE = "w480dp-h200dp-land-mdpi"
        const val WIDTH_PX = 480
        const val STATUS_PX = 24
        const val CUTOUT_PX = 40
        const val BUTTONS_PX = 48
    }
}
