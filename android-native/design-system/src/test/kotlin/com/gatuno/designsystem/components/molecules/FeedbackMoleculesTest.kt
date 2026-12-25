package com.gatuno.designsystem.components.molecules

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.WifiOffIcon
import com.gatuno.designsystem.components.atoms.ButtonLabel
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

private const val MESSAGE = "Nothing here"

@RunWith(RobolectricTestRunner::class)
class FeedbackMoleculesTest {
    @get:Rule
    val rule = createComposeRule()

    private fun show(content: @Composable () -> Unit) =
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) { content() }
        }

    private fun wide(content: @Composable () -> Unit) = show { Box(Modifier.requiredWidth(1000.dp)) { content() } }

    private val isHeading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)

    @Test
    fun footer_loading_shows_the_indicator_and_no_retry() {
        show { LoadMoreFooter(LoadMoreState.Loading) }
        rule.onNodeWithContentDescription(stringRes(R.string.common_loading)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.error_retry)).assertDoesNotExist()
    }

    @Test
    fun footer_failed_shows_the_message_and_retries() {
        var retries = 0
        show { LoadMoreFooter(LoadMoreState.Failed(MESSAGE) { retries++ }) }
        rule.onNodeWithText(MESSAGE).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.error_retry)).performClick()
        assertEquals(1, retries)
    }

    @Test
    fun empty_view_title_is_a_heading_and_the_icon_is_excluded() {
        show { EmptyView(WifiOffIcon, "Title", MESSAGE) }
        rule.onNodeWithText("Title").assert(isHeading)
        rule.onNodeWithText(MESSAGE).assertIsDisplayed()
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.ContentDescription)).assertDoesNotExist()
    }

    @Test
    fun empty_view_action_is_optional_and_clickable() {
        var clicks = 0
        show { EmptyView(WifiOffIcon, "Title", MESSAGE, action = EmptyAction(ButtonLabel("Do it"), { clicks++ })) }
        rule.onNodeWithText("Do it").performClick()
        assertEquals(1, clicks)
    }

    @Test
    fun empty_view_without_action_draws_no_button() {
        show { EmptyView(WifiOffIcon, "Title", MESSAGE) }
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.Role)).assertDoesNotExist()
    }

    @Test
    fun error_view_retries_and_goes_back() {
        var retries = 0
        var backs = 0
        show { ErrorView(MESSAGE, { retries++ }, onBack = { backs++ }) }
        rule.onNodeWithText(MESSAGE).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.error_retry)).performClick()
        rule.onNodeWithText(stringRes(R.string.error_back)).performClick()
        assertEquals(1, retries)
        assertEquals(1, backs)
    }

    @Test
    fun error_view_announces_its_message_and_shows_a_busy_retry() {
        var retries = 0
        show { ErrorView(MESSAGE, { retries++ }, retry = ButtonState.Loading) }
        rule
            .onNodeWithText(MESSAGE)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
        rule
            .onNodeWithText(stringRes(R.string.error_retry))
            .assert(
                SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(R.string.common_loading)),
            ).performClick()
        assertEquals(0, retries)
    }

    @Test
    fun error_view_without_back_draws_no_back_button() {
        show { ErrorView(MESSAGE, {}) }
        rule.onNodeWithText(stringRes(R.string.error_back)).assertDoesNotExist()
    }

    @Test
    fun offline_empty_view_shows_its_texts_and_retries() {
        var retries = 0
        show { OfflineEmptyView({ retries++ }) }
        rule.onNodeWithText(stringRes(R.string.offline_empty_title)).assert(isHeading)
        rule.onNodeWithText(stringRes(R.string.offline_empty_message)).assertIsDisplayed()
        rule.onNodeWithText(stringRes(R.string.error_retry)).performClick()
        assertEquals(1, retries)
    }

    @Test
    fun offline_empty_view_announces_the_message_of_a_page_that_saves_nothing() {
        var retries = 0
        show { OfflineEmptyView(MESSAGE, { retries++ }) }
        rule
            .onNodeWithText(MESSAGE)
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
        rule.onNodeWithText(stringRes(R.string.offline_empty_message)).assertDoesNotExist()
        rule.onNodeWithText(stringRes(R.string.error_retry)).performClick()
        assertEquals(1, retries)
    }

    @Test
    fun offline_empty_view_has_no_back_arrow_unless_given_one_and_draws_its_footer() {
        show { OfflineEmptyView({}, footer = { Text("footer") }) }
        rule.onNodeWithContentDescription(stringRes(R.string.error_back)).assertDoesNotExist()
        rule.onNodeWithText("footer").assertIsDisplayed()
    }

    /** Without the arrow the page has its own bar: both texts are live regions and there is no pane. */
    @Test
    fun offline_empty_view_without_an_arrow_announces_both_texts_and_is_no_pane() {
        show { OfflineEmptyView({}) }
        val live = SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite)
        rule.onNodeWithText(stringRes(R.string.offline_empty_title)).assert(live)
        rule.onNodeWithText(stringRes(R.string.offline_empty_message)).assert(live)
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.PaneTitle)).assertDoesNotExist()
    }

    @Test
    fun offline_empty_view_back_arrow_calls_back() {
        var backs = 0
        show { OfflineEmptyView({}, onBack = { backs++ }) }
        rule.onNodeWithContentDescription(stringRes(R.string.error_back)).performClick()
        assertEquals(1, backs)
    }

    @Test
    fun offline_empty_view_retrying_shows_loading_and_swallows_the_click() {
        var retries = 0
        show { OfflineEmptyView({ retries++ }, retry = ButtonState.Loading) }
        rule
            .onNodeWithText(stringRes(R.string.error_retry))
            .assert(
                SemanticsMatcher.expectValue(SemanticsProperties.StateDescription, stringRes(R.string.common_loading)),
            ).performClick()
        assertEquals(0, retries)
    }

    @Test
    fun empty_view_text_column_is_capped_at_480dp_including_padding() {
        wide { EmptyView(WifiOffIcon, "Title", MESSAGE) }
        rule.onNodeWithText(MESSAGE).assertWidthIsEqualTo(432.dp)
    }

    @Test
    fun error_view_text_column_is_capped_at_480dp_including_padding() {
        wide { ErrorView(MESSAGE, {}) }
        rule.onNodeWithText(MESSAGE).assertWidthIsEqualTo(432.dp)
    }

    @Test
    fun offline_empty_view_text_column_is_capped_at_480dp_including_padding() {
        wide { OfflineEmptyView({}) }
        rule.onNodeWithText(stringRes(R.string.offline_empty_message)).assertWidthIsEqualTo(432.dp)
    }

    @Test
    fun text_column_fills_a_narrow_window() {
        show { Box(Modifier.requiredWidth(300.dp)) { ErrorView(MESSAGE, {}) } }
        rule.onNodeWithText(MESSAGE).assertWidthIsEqualTo(252.dp)
    }

    @Test
    fun banner_is_one_polite_live_region_with_the_offline_message() {
        show { OfflineBanner(BannerVisibility.Visible, Modifier.testTag("banner")) }
        rule
            .onNodeWithText(stringRes(R.string.offline_banner_message))
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
            .assertIsDisplayed()
    }

    @Test
    fun banner_hidden_is_not_in_the_tree() {
        show { OfflineBanner(BannerVisibility.Hidden) }
        rule.onNodeWithText(stringRes(R.string.offline_banner_message)).assertDoesNotExist()
    }

    @Test
    fun banner_is_excluded_from_semantics_while_collapsing() {
        var visibility by mutableStateOf(BannerVisibility.Visible)
        rule.mainClock.autoAdvance = false
        show { OfflineBanner(visibility) }
        rule.mainClock.advanceTimeBy(1000)
        rule.onNodeWithText(stringRes(R.string.offline_banner_message)).assertIsDisplayed()
        rule.runOnUiThread { visibility = BannerVisibility.Hidden }
        // Part way through the collapse: the strip is still drawn but no longer true.
        rule.mainClock.advanceTimeBy(48)
        // Still drawn: the strip has not finished collapsing.
        rule.onNodeWithText(stringRes(R.string.offline_banner_message), useUnmergedTree = true).assertExists()
        rule.mainClock.advanceTimeBy(100)
        rule.onNodeWithText(stringRes(R.string.offline_banner_message)).assertDoesNotExist()
        rule.mainClock.advanceTimeBy(1000)
        rule.onNodeWithText(stringRes(R.string.offline_banner_message)).assertDoesNotExist()
    }

    @Test
    fun form_message_is_one_node_and_a_polite_live_region() {
        show { FormMessage(MESSAGE, kind = FormMessageKind.Unreachable) }
        rule
            .onNodeWithText(MESSAGE)
            .assertIsDisplayed()
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
    }
}
