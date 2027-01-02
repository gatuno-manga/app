package com.gatuno.features.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.doubleClick
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ReaderChapter
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderState
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The overlay bars of the frame (`READ-C9` to `READ-C11`, `READ-A1`, `READ-A2`, `READ-A6`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h800dp")
class ReaderBarsTest {
    @get:Rule
    val rule = createComposeRule()

    private var state by mutableStateOf<ReaderState>(ReaderState.Loaded(between()))
    private var doubleTaps = 0
    private val sent = mutableListOf<String>()
    private var takesDoubleTaps = false
    private lateinit var events: ReaderContentEvents

    private fun show() {
        val content: @Composable (ReaderChapter, ReaderContentEvents) -> Unit = { _, given -> Content(given) }
        val actions =
            ReaderActions(
                onRetry = {},
                onBack = { sent += "back" },
                onPrevious = { sent += "previous" },
                onNext = { sent += "next" },
                onPageVisible = { sent += "page $it" },
                onOpenSettings = { sent += "settings" },
            )
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ReaderFrame(state, null, actions, ReaderSlots(content, content, content))
            }
        }
    }

    @Composable
    private fun Content(given: ReaderContentEvents) {
        events = given
        val own = if (takesDoubleTaps) Modifier.readerTaps(given.onTap) { doubleTaps++ } else Modifier
        Box(Modifier.fillMaxSize().then(own).testTag("content"))
    }

    private fun touch(tag: String = "content") {
        rule.onNodeWithTag(tag).performTouchInput {
            down(center)
            up()
        }
    }

    private fun tap() {
        touch()
        rule.waitForIdle()
    }

    private val back get() = stringRes(DesignR.string.error_back)
    private val next get() = stringRes(R.string.reader_reading_next_chapter)
    private val previous get() = stringRes(R.string.reader_reading_previous_chapter)
    private val pill get() = stringRes(R.string.reader_reading_page_progress).format(12, 19, 63)
    private val line get() = stringRes(R.string.reader_reading_progress).format(63)

    private fun assertBarsAbsent() {
        listOf(back, next, previous, line).forEach { rule.onNodeWithContentDescription(it).assertDoesNotExist() }
        listOf(pill, "Book", "Chapter 1").forEach { rule.onNodeWithText(it).assertDoesNotExist() }
    }

    @Test
    fun the_bars_are_hidden_on_open_and_not_in_the_semantics_tree() {
        show()

        assertBarsAbsent()
    }

    @Test
    fun a_tap_shows_the_bars_and_another_hides_them() {
        show()

        tap()
        rule.onNodeWithContentDescription(back).assertIsDisplayed()
        rule.onNodeWithText(pill).assertIsDisplayed()
        tap()

        assertBarsAbsent()
    }

    private fun clickLabelled(id: Int) =
        SemanticsMatcher("click is ${stringRes(id)}") {
            it.config.getOrNull(SemanticsActions.OnClick)?.label == stringRes(id)
        }

    @Test
    fun a_screen_reader_shows_and_hides_the_bars_with_an_action_that_says_which() {
        show()

        rule
            .onNode(clickLabelled(R.string.reader_reading_show_controls))
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.onNodeWithContentDescription(back).assertIsDisplayed()
        rule
            .onNode(clickLabelled(R.string.reader_reading_hide_controls))
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()

        assertBarsAbsent()
    }

    @Test
    fun while_the_bars_are_hidden_the_node_that_brings_them_back_has_a_name() {
        show()
        val name = stringRes(R.string.reader_reading_show_controls)

        rule.onNodeWithContentDescription(name).assertHasClickAction().performSemanticsAction(SemanticsActions.OnClick)
        rule.waitForIdle()

        rule.onNodeWithContentDescription(name).assertDoesNotExist()
        rule.onNodeWithTag("content").assertExists()
    }

    @Test
    fun with_a_double_tap_in_the_content_the_single_tap_waits_and_a_double_one_shows_nothing() {
        takesDoubleTaps = true
        show()
        rule.mainClock.autoAdvance = false

        touch()
        rule.mainClock.advanceTimeBy(BEFORE_THE_TIMEOUT)
        rule.onNodeWithContentDescription(back).assertDoesNotExist()
        rule.mainClock.advanceTimeBy(PAST_THE_TIMEOUT)
        rule.onNodeWithContentDescription(back).assertExists()

        rule.onNodeWithTag("content").performTouchInput { doubleClick() }
        rule.mainClock.advanceTimeBy(PAST_THE_TIMEOUT)

        assertEquals(1, doubleTaps)
        rule.onNodeWithContentDescription(back).assertExists()
    }

    @Test
    fun the_top_bar_names_the_book_and_the_chapter_and_shows_the_progress_of_an_image_one() {
        show()
        tap()

        rule.onNodeWithContentDescription(back).assertHasClickAction().performClick()
        rule.onNodeWithText("Book").assertIsDisplayed()
        rule.onNodeWithText("Chapter 1").assertIsDisplayed()
        rule.onNodeWithContentDescription(line).assertIsDisplayed()
        assertEquals(listOf("back"), sent)
    }

    @Test
    fun a_chapter_with_no_title_is_named_by_its_number() {
        state = ReaderState.Loaded(between().copy(title = null, number = "10.5"))
        show()
        tap()

        rule.onNodeWithText(stringRes(R.string.reader_reading_chapter_number).format("10.5")).assertIsDisplayed()
    }

    @Test
    @Config(qualifiers = "pt-w400dp-h800dp")
    fun in_portuguese_the_number_of_a_chapter_with_no_title_has_a_comma() {
        state = ReaderState.Loaded(between().copy(title = null, number = "10.5"))
        show()
        tap()

        rule.onNodeWithText("Capítulo 10,5").assertIsDisplayed()
    }

    @Test
    fun the_line_and_the_pill_follow_the_page_the_content_says() {
        show()
        tap()

        rule.runOnUiThread { events.onPageVisible(18) }
        rule.waitForIdle()

        rule.onNodeWithText(stringRes(R.string.reader_reading_page_progress).format(19, 19, 100)).assertIsDisplayed()
        rule.onNodeWithContentDescription(stringRes(R.string.reader_reading_progress).format(100)).assertExists()
        assertEquals(listOf("page 18"), sent)
    }

    private val settings get() = stringRes(R.string.reader_reading_settings_action)

    @Test
    fun a_text_chapter_says_how_much_was_read_before_its_title_and_has_the_line_and_no_pill() {
        state = ReaderState.Loaded(between(ReaderContentType.TEXT))
        show()
        tap()

        rule
            .onNodeWithText(stringRes(R.string.reader_reading_chapter_percent).format(63, "Chapter 1"))
            .assertIsDisplayed()
        rule.onNodeWithContentDescription(line).assertIsDisplayed()
        rule.onNodeWithText(pill).assertDoesNotExist()
    }

    @Test
    fun a_text_chapter_has_one_settings_button_in_the_bottom_bar() {
        state = ReaderState.Loaded(between(ReaderContentType.TEXT))
        show()
        tap()

        rule
            .onNodeWithContentDescription(settings)
            .assertIsEnabled()
            .assertWidthIsAtLeast(48.dp)
            .assertHeightIsAtLeast(48.dp)
            .performClick()
        rule.waitForIdle()

        assertEquals(listOf("settings"), sent)
        val bar = rule.onNodeWithContentDescription(settings).getBoundsInRoot()
        assertTrue("${bar.top}", bar.top > 400.dp)
        assertTrue(bar.left > rule.onNodeWithContentDescription(previous).getBoundsInRoot().right)
        assertTrue(bar.right < rule.onNodeWithContentDescription(next).getBoundsInRoot().left)
    }

    @Test
    fun image_and_document_chapters_have_no_settings_button() {
        show()
        tap()
        rule.onNodeWithContentDescription(settings).assertDoesNotExist()

        state = ReaderState.Loaded(between(ReaderContentType.DOCUMENT, pages = 0, startPage = 0))
        rule.waitForIdle()

        rule.onNodeWithContentDescription(next).assertExists()
        rule.onNodeWithContentDescription(settings).assertDoesNotExist()
    }

    @Test
    fun a_chapter_with_no_pages_has_no_pill_and_no_progress_line() {
        state = ReaderState.Loaded(between(ReaderContentType.DOCUMENT, pages = 0, startPage = 0))
        show()
        tap()

        rule.onNodeWithContentDescription(next).assertIsDisplayed()
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo)).assertDoesNotExist()
        rule.onNodeWithText(stringRes(R.string.reader_reading_page_progress).format(1, 0, 0)).assertDoesNotExist()
    }

    @Test
    fun previous_and_next_are_labelled_buttons_of_at_least_48dp() {
        show()
        tap()

        listOf(previous, next).forEach {
            rule
                .onNodeWithContentDescription(it)
                .assertIsEnabled()
                .assertWidthIsAtLeast(48.dp)
                .assertHeightIsAtLeast(48.dp)
                .performClick()
        }

        assertEquals(listOf("previous", "next"), sent)
    }

    @Test
    fun a_missing_neighbour_is_disabled_and_one_not_downloaded_says_so() {
        state =
            ReaderState.Loaded(
                between().copy(previous = ReaderNeighbour.None, next = ReaderNeighbour.NotDownloaded(NEXT)),
            )
        show()
        tap()
        val offline = stringRes(R.string.reader_reading_next_chapter_not_downloaded)

        rule.onNodeWithContentDescription(previous).assertIsNotEnabled().performClick()
        rule.onNodeWithContentDescription(offline).assertIsNotEnabled().performClick()
        rule.onNodeWithContentDescription(next).assertDoesNotExist()

        assertEquals(emptyList<String>(), sent)
        // A tap on a disabled item is not a tap on the page.
        rule.onNodeWithContentDescription(back).assertExists()
    }

    @Test
    fun a_tap_on_a_bar_does_not_reach_the_page() {
        show()
        tap()

        rule.onNodeWithText("Book").performTouchInput {
            down(center)
            up()
        }
        rule.waitForIdle()

        rule.onNodeWithContentDescription(back).assertExists()
    }

    private companion object {
        const val BEFORE_THE_TIMEOUT = 200L
        const val PAST_THE_TIMEOUT = 600L
    }
}
