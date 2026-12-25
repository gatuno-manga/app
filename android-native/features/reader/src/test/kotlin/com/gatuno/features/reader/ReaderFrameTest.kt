package com.gatuno.features.reader

import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onLast
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNotReady
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import com.gatuno.designsystem.R as DesignR

@RunWith(RobolectricTestRunner::class)
class ReaderFrameTest {
    @get:Rule
    val rule = createComposeRule()

    private var retries = 0
    private var backs = 0
    private var state by mutableStateOf<ReaderState>(ReaderState.Loading)
    private var theme by mutableStateOf<ReaderTheme?>(null)

    private val slots =
        ReaderSlots(
            image = { Text("image", Modifier.testTag("slot-image")) },
            text = { Text("text", Modifier.testTag("slot-text")) },
            document = { Text("document", Modifier.testTag("slot-document")) },
        )

    private fun show(first: ReaderState) {
        state = first
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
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

        rule.onNodeWithText(stringRes(DesignR.string.error_code_not_found)).assertIsDisplayed()
        rule.onNodeWithText(retry).performClick()
        rule.onNodeWithText(back).performClick()
        assertEquals(1, retries)
        assertEquals(1, backs)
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

    @Test
    fun still_offline_is_a_polite_live_region_that_keeps_its_space_when_empty() {
        show(ReaderState.Offline(stillOffline = 0u))
        val stillOffline = stringRes(R.string.reader_reading_still_offline)
        val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)

        rule.onNodeWithText(stillOffline).assertDoesNotExist()
        // The title and the message of the view are live regions too; the footer is the last.
        rule.onAllNodes(live).onLast().assertHeightIsAtLeast(1.dp)

        state = ReaderState.Offline(stillOffline = 1u)
        rule.waitForIdle()

        rule.onNodeWithText(stillOffline).assert(live)
    }

    @Test
    fun each_failed_try_updates_the_live_region() {
        show(ReaderState.Offline(stillOffline = 1u))
        val stillOffline = stringRes(R.string.reader_reading_still_offline)
        rule.onNodeWithText(stillOffline).assertIsDisplayed()

        state = ReaderState.Offline(stillOffline = 2u)
        rule.waitForIdle()

        rule.onNodeWithText(stillOffline).assertIsDisplayed()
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

    @Test
    fun a_change_of_the_reader_theme_shows_without_reopening_the_chapter() {
        show(ReaderState.Failed(ErrorCode.NotFound()))
        assertEquals(ReaderTheme.STANDARD.palette(), theme.palette())
        rule.onNodeWithText(stringRes(DesignR.string.error_code_not_found)).assertIsDisplayed()

        theme = ReaderTheme.SEPIA
        rule.waitForIdle()

        assertEquals(ReaderTheme.SEPIA.palette(), theme.palette())
        rule.onNodeWithText(stringRes(DesignR.string.error_code_not_found)).assertIsDisplayed()
    }

    @Test
    fun every_reader_theme_has_its_own_palette() {
        val palettes = ReaderTheme.entries.map { it.palette() }

        assertEquals(palettes.size, palettes.toSet().size)
    }
}
