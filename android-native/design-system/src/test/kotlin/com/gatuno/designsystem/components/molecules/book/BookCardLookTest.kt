package com.gatuno.designsystem.components.molecules.book

import android.graphics.Bitmap
import android.graphics.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.SideEffect
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PixelMap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.input.InputMode
import androidx.compose.ui.input.InputModeManager
import androidx.compose.ui.platform.LocalInputModeManager
import androidx.compose.ui.platform.ViewRootForTest
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.getUnclippedBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val CARD = "card"
private const val PAGE = "page"

/** The left edge of the cover on the page, in pixels of the 1x test screen. */
private const val LEFT = 40
private val Book = BookSummary("A title long enough to need the two lines of its area, and more", BookKind.Manga, null)

/** What semantics do not say of the book molecules: the focus ring as pixels, and the size of the real texts. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class BookCardLookTest {
    @get:Rule
    val rule = createComposeRule()

    private val focus = FocusRequester()
    private var ring = Color.Unspecified
    private lateinit var inputMode: InputModeManager

    private fun show(content: @Composable () -> Unit) =
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                val primary = MaterialTheme.colorScheme.primary
                val input = LocalInputModeManager.current
                SideEffect {
                    ring = primary
                    inputMode = input
                }
                content()
            }
        }

    /** The focus of a keyboard: with the finger a card takes none. */
    @OptIn(ExperimentalComposeUiApi::class)
    private fun focusCard() {
        rule.runOnIdle { inputMode.requestInputMode(InputMode.Keyboard) }
        rule.runOnIdle { assertTrue(focus.requestFocus()) }
        rule.waitForIdle()
    }

    /** `captureToImage` waits for a frame that Robolectric never draws. */
    private fun drawn(): PixelMap {
        val view = (rule.onRoot().fetchSemanticsNode().root as ViewRootForTest).view
        val bitmap = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        rule.runOnUiThread { view.draw(Canvas(bitmap)) }
        return bitmap.asImageBitmap().toPixelMap()
    }

    /** 2 dp of ring, then the gap of 2 dp, then the cover, which is drawn as without the focus. */
    private fun assertRing(card: @Composable (Modifier) -> Unit) {
        show { Box(Modifier.padding(LEFT.dp)) { card(Modifier.width(180.dp).focusRequester(focus)) } }
        val y = LEFT + 50
        val before = drawn()
        focusCard()
        val after = drawn()

        for (x in LEFT - 6..LEFT + 6) {
            val outside = LEFT - x
            if (outside in 3..4) {
                assertEquals("$outside px outside", ring, after[x, y])
                assertNotEquals("$outside px outside", ring, before[x, y])
            } else {
                assertEquals("$outside px outside", before[x, y], after[x, y])
            }
        }
    }

    @Test
    fun the_focus_ring_of_a_grid_card_is_outside_the_cover_after_a_gap() = assertRing { BookGridCard(Book, {}, it) }

    @Test
    fun the_focus_ring_of_a_cover_card_is_outside_the_cover_after_a_gap() = assertRing { BookCoverCard(Book, {}, it) }

    @Test
    fun the_focus_ring_of_a_list_row_is_outside_the_row_after_a_gap() = assertRing { BookListRow(Book, {}, it) }

    @Test
    fun a_list_that_scrolls_to_a_focused_card_shows_its_whole_ring() {
        show {
            Column(Modifier.testTag(PAGE).height(300.dp).verticalScroll(rememberScrollState())) {
                BookCoverCard(Book, {}, Modifier.width(180.dp))
                BookCoverCard(Book, {}, Modifier.testTag(CARD).width(180.dp).focusRequester(focus))
                BookCoverCard(Book, {}, Modifier.width(180.dp))
            }
        }
        focusCard()
        val page = rule.onNodeWithTag(PAGE).getUnclippedBoundsInRoot()
        val card = rule.onNodeWithTag(CARD).getUnclippedBoundsInRoot()
        assertEquals(4f, (page.bottom - card.bottom).value, 0.5f)
    }

    /** At 1x the height of each line is rounded up to a whole dp. */
    @Test
    @Config(qualifiers = "xxxhdpi")
    fun the_grid_card_is_312_dp_high_with_two_whole_lines_of_title() {
        show { BookGridCard(Book, {}, Modifier.testTag(CARD).width(BookMetrics.Grid.width)) }
        rule.onNodeWithTag(CARD).assertHeightIsEqualTo(BookMetrics.Grid.height)

        val layouts = mutableListOf<TextLayoutResult>()
        val title = rule.onNodeWithText(Book.title, useUnmergedTree = true).fetchSemanticsNode()
        checkNotNull(title.config[SemanticsActions.GetTextLayoutResult].action)(layouts)
        assertEquals(2, layouts.single().lineCount)
        assertTrue(layouts.single().isLineEllipsized(1))
    }

    @Test
    fun the_badge_has_the_name_of_each_type_and_a_book_with_no_type_has_none() {
        val names = BookKind.entries.map { stringRes(it.label) }
        show {
            Column {
                BookKind.entries.forEach { BookListRow(BookSummary("Typed", it, null), {}) }
                BookListRow(BookSummary("Untyped", null, null), {})
            }
        }
        val texts =
            rule
                .onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.Text), useUnmergedTree = true)
                .fetchSemanticsNodes()
                .map { it.config[SemanticsProperties.Text].single().text }
        assertEquals(names.toSet(), (texts - setOf("Typed", "Untyped")).toSet())
        assertEquals(names.size, (texts - setOf("Typed", "Untyped")).size)
    }
}
