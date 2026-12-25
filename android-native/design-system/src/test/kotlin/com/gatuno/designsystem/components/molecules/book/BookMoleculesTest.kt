package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.height
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.components.assertWhole
import com.gatuno.designsystem.components.atoms.ImageTestTags
import com.gatuno.designsystem.image.COVER
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.ScriptedImagePaths
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import kotlin.coroutines.EmptyCoroutineContext

private const val TAG = "subject"
private const val TITLE = "Blue Period"
private const val LABEL = "Blue Period, Manga"
private const val LONG_TITLE = "A very long title that needs more than two lines at any font scale to be shown"

private typealias Card = @Composable (title: String, cover: ImageResource?, onClick: () -> Unit) -> Unit

private fun manga(
    title: String,
    cover: ImageResource? = null,
) = BookSummary(title, BookKind.Manga, cover, description = "A story about art.")

private val Grid: Card = { title, cover, onClick ->
    BookGridCard(manga(title, cover), onClick, Modifier.testTag(TAG))
}
private val CoverOnly: Card = { title, cover, onClick ->
    BookCoverCard(manga(title, cover), onClick, Modifier.testTag(TAG))
}
private val Row: Card = { title, cover, onClick ->
    BookListRow(manga(title, cover), onClick, Modifier.testTag(TAG))
}

/** The grid card, the cover-only card and the list row, each tested with the same cases. */
@RunWith(RobolectricTestRunner::class)
class BookMoleculesTest {
    @get:Rule
    val rule = createComposeRule()

    private val failing = ScriptedImagePaths({ throw ImageException.Unreachable() })

    private fun show(
        fontScale: Float = 1f,
        card: @Composable () -> Unit,
    ) = rule.setContent {
        GatunoTheme(ThemeChoice.Light, false) {
            ImagePathsProvider(failing, EmptyCoroutineContext) {
                val density = LocalDensity.current
                CompositionLocalProvider(LocalDensity provides Density(density.density, fontScale)) { card() }
            }
        }
    }

    private fun assertOneButton(card: Card) {
        show { card(TITLE, COVER, {}) }
        rule
            .onNodeWithContentDescription(LABEL)
            .assert(hasClickAction())
            .assert(SemanticsMatcher("is a button") { it.config.getOrNull(SemanticsProperties.Role) == Role.Button })
            .assertHeightIsAtLeast(48.dp)
        // The cover and the badge are not items of their own.
        rule.onNodeWithTag(ImageTestTags.ERROR).assertDoesNotExist()
    }

    private fun assertTapOnce(card: Card) {
        var taps = 0
        show { card(TITLE, COVER) { taps++ } }
        rule.onNodeWithContentDescription(LABEL).performClick()
        assertEquals(1, taps)
    }

    private fun assertNoCover(card: Card) {
        show { card(TITLE, null, {}) }
        rule.waitForIdle()
        rule.onNodeWithTag(ImageTestTags.ERROR, useUnmergedTree = true).assertExists()
        rule.onNodeWithContentDescription(LABEL).assertExists()
    }

    private fun assertFailedCover(card: Card) {
        show { card(TITLE, COVER, {}) }
        rule.waitForIdle()
        rule.onNodeWithTag(ImageTestTags.ERROR, useUnmergedTree = true).assertExists()
        assertEquals(1, failing.asked.size)
        rule.onNodeWithContentDescription(LABEL).assertExists()
    }

    @Test
    fun the_grid_card_is_one_button_named_by_title_and_type() = assertOneButton(Grid)

    @Test
    fun the_cover_card_is_one_button_named_by_title_and_type() = assertOneButton(CoverOnly)

    @Test
    fun the_list_row_is_one_button_named_by_title_and_type() = assertOneButton(Row)

    @Test
    fun a_tap_on_the_grid_card_calls_on_click_once() = assertTapOnce(Grid)

    @Test
    fun a_tap_on_the_cover_card_calls_on_click_once() = assertTapOnce(CoverOnly)

    @Test
    fun a_tap_on_the_list_row_calls_on_click_once() = assertTapOnce(Row)

    /** The long press is an action of its own for a screen reader, with a label, and the tap stays. */
    private fun assertLongPress(card: @Composable (onLongPress: () -> Unit) -> Unit) {
        var presses = 0
        show { card { presses++ } }
        val node = rule.onNodeWithContentDescription(LABEL).assert(hasClickAction())
        val label = stringRes(R.string.book_actions)
        node.assert(
            SemanticsMatcher("has a labelled long press") {
                it.config.getOrNull(SemanticsActions.OnLongClick)?.label == label
            },
        )
        node.performTouchInput { longClick() }
        assertEquals(1, presses)
        val custom = node.fetchSemanticsNode().config[SemanticsActions.CustomActions].single()
        assertEquals(label, custom.label)
        rule.runOnIdle { custom.action() }
        assertEquals(2, presses)
    }

    @Test
    fun a_long_press_of_the_grid_card_is_a_custom_action() =
        assertLongPress { BookGridCard(manga(TITLE), {}, Modifier, it) }

    @Test
    fun a_long_press_of_the_cover_card_is_a_custom_action() =
        assertLongPress { BookCoverCard(manga(TITLE), {}, Modifier, it) }

    @Test
    fun a_long_press_of_the_list_row_is_a_custom_action() =
        assertLongPress { BookListRow(manga(TITLE), {}, Modifier, it) }

    @Test
    fun a_card_with_no_quick_actions_offers_none() {
        show { BookGridCard(manga(TITLE), {}) }
        val config = rule.onNodeWithContentDescription(LABEL).fetchSemanticsNode().config
        assertNull(config.getOrNull(SemanticsActions.OnLongClick))
        assertNull(config.getOrNull(SemanticsActions.CustomActions))
    }

    @Test
    fun a_grid_card_with_no_cover_shows_the_placeholder() = assertNoCover(Grid)

    @Test
    fun a_cover_card_with_no_cover_shows_the_placeholder() = assertNoCover(CoverOnly)

    @Test
    fun a_list_row_with_no_cover_shows_the_placeholder() = assertNoCover(Row)

    @Test
    fun a_grid_card_whose_cover_fails_shows_the_placeholder() = assertFailedCover(Grid)

    @Test
    fun a_cover_card_whose_cover_fails_shows_the_placeholder() = assertFailedCover(CoverOnly)

    @Test
    fun a_list_row_whose_cover_fails_shows_the_placeholder() = assertFailedCover(Row)

    @Test
    fun a_book_with_no_type_is_named_by_its_title_alone() {
        show { BookGridCard(BookSummary(TITLE, null, null), {}, Modifier.testTag(TAG)) }
        rule.onNodeWithContentDescription(TITLE).assert(hasClickAction())
    }

    @Test
    fun the_grid_card_is_the_design_size_in_a_180_dp_cell() {
        show { BookGridCard(manga(TITLE), {}, Modifier.testTag(TAG).widthDp(180)) }
        rule
            .onNodeWithTag(
                TAG,
            ).assertWidthIsEqualTo(BookMetrics.Grid.width)
            .assertHeightIsAtLeast(BookMetrics.GridCover.height)
        // The text metrics of Robolectric are not the device's, so only the cover is exact.
        rule
            .onNodeWithTag(ImageTestTags.ERROR, useUnmergedTree = true)
            .assertHeightIsEqualTo(BookMetrics.GridCover.height)
    }

    @Test
    fun the_cover_card_is_2_to_3() {
        show { BookCoverCard(manga(TITLE), {}, Modifier.testTag(TAG).widthDp(180)) }
        rule
            .onNodeWithTag(
                TAG,
            ).assertWidthIsEqualTo(BookMetrics.CoverOnly.width)
            .assertHeightIsEqualTo(BookMetrics.CoverOnly.height)
    }

    @Test
    fun the_list_row_has_a_70_by_100_cover_and_is_100_high() {
        show { BookListRow(manga(TITLE), {}, Modifier.testTag(TAG)) }
        rule.onNodeWithTag(TAG).assertHeightIsEqualTo(BookMetrics.Row.height)
        rule
            .onNodeWithTag(ImageTestTags.ERROR, useUnmergedTree = true)
            .assertWidthIsEqualTo(BookMetrics.RowCover.width)
            .assertHeightIsEqualTo(BookMetrics.RowCover.height)
    }

    private fun assertBadgeWhole(
        fontScale: Float,
        card: @Composable (BookSummary) -> Unit,
    ) {
        show(fontScale) { card(BookSummary(TITLE, BookKind.Manhwa, null)) }
        rule.waitForIdle()
        rule.assertWhole("Manhwa")
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_badge_of_a_list_row_is_whole_at_font_scale_100() = assertBadgeWhole(1f) { BookListRow(it, {}) }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_badge_of_a_list_row_is_whole_and_the_cover_keeps_its_size_at_font_scale_200() {
        assertBadgeWhole(2f) { BookListRow(it, {}) }
        rule
            .onNodeWithTag(ImageTestTags.ERROR, useUnmergedTree = true)
            .assertWidthIsEqualTo(BookMetrics.RowCover.width)
            .assertHeightIsEqualTo(BookMetrics.RowCover.height)
    }

    @Test
    @GraphicsMode(GraphicsMode.Mode.NATIVE) // real text sizes
    fun the_badge_of_a_narrow_grid_card_is_whole_at_font_scale_200() =
        assertBadgeWhole(2f) { BookGridCard(it, {}, Modifier.widthDp(76)) }

    /** A short and a long title side by side, as two cells of one grid row. */
    private fun showTwoCards(fontScale: Float) =
        show(fontScale) {
            androidx.compose.foundation.layout.Row(Modifier.requiredWidth(400.dp)) {
                BookGridCard(manga("Short"), {}, Modifier.testTag("short").widthDp(180))
                BookGridCard(manga(LONG_TITLE), {}, Modifier.testTag("long").widthDp(180))
            }
        }

    private fun height(tag: String): Float =
        rule
            .onNodeWithTag(tag)
            .getUnclippedBoundsInRoot()
            .height.value

    @Test
    fun a_short_and_a_long_title_make_cards_of_one_height_at_font_scale_100() {
        showTwoCards(1f)
        assertEquals(height("long"), height("short"), 0.5f)
    }

    @Test
    fun a_short_and_a_long_title_make_cards_of_one_height_at_font_scale_200() {
        showTwoCards(2f)
        assertEquals(height("long"), height("short"), 0.5f)
        // The two-line area grew with the text.
        assertTrue(height("long") > BookMetrics.GridCover.height.value)
    }

    private fun Modifier.widthDp(width: Int): Modifier = width(width.dp).then(this)
}
