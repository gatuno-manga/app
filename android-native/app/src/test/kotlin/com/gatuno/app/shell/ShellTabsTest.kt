package com.gatuno.app.shell

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsEqualTo
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotSelected
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.assertWidthIsEqualTo
import androidx.compose.ui.test.hasAnyChild
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The bar, the rail and the state of the tabs (`HOME-C13` to `HOME-C16`, `HOME-A4`, `HOME-A5`). */
@RunWith(RobolectricTestRunner::class)
internal class ShellTabsTest : ShellTest() {
    private fun show(width: Dp = ShellFixture.COMPACT) {
        compose.setContent { fixture.Shell(width) }
        compose.waitForIdle()
    }

    @Test
    fun below_600dp_the_three_tabs_are_a_bottom_bar_in_the_order_of_the_table() {
        show(599.dp)

        val tops =
            listOf("Home", "Library", "Books").map {
                compose
                    .onNodeWithContentDescription(it)
                    .assertIsDisplayed()
                    .fetchSemanticsNode()
                    .boundsInRoot
            }
        // One row: same top, each to the right of the one before.
        assertEquals(1, tops.map { it.top }.distinct().size)
        assertEquals(tops.sortedBy { it.left }, tops)
        // At the bottom of the window, not on its side.
        assertTrue(tops.first().top > tops.first().left)
    }

    @Test
    fun from_600dp_the_three_tabs_are_an_80dp_rail() {
        show(600.dp)

        val bounds =
            listOf("Home", "Library", "Books").map {
                compose
                    .onNodeWithContentDescription(it)
                    .assertIsDisplayed()
                    .fetchSemanticsNode()
                    .boundsInRoot
            }
        assertEquals(1, bounds.map { it.left }.distinct().size)
        assertEquals(bounds.sortedBy { it.top }, bounds)
        compose.onNodeWithContentDescription("Home").assertWidthIsEqualTo(80.dp)
    }

    @Test
    fun a_screen_reader_reads_the_tabs_and_the_screen_as_two_groups_in_the_bar_and_in_the_rail() {
        val group = SemanticsMatcher.expectValue(SemanticsProperties.IsTraversalGroup, true)
        var width by mutableStateOf(ShellFixture.COMPACT)
        compose.setContent { fixture.Shell(width) }

        for (next in listOf(ShellFixture.COMPACT, ShellFixture.WIDE)) {
            width = next
            compose.waitForIdle()
            compose.onNodeWithTag(TAB_CONTENT_TAG).assert(group).assert(hasAnyDescendant(hasText("screen Home")))
            compose.onNode(group and hasAnyChild(hasContentDescription("Library"))).assertExists()
        }
    }

    @Test
    fun a_tab_item_fills_80dp_in_the_bar_and_in_the_rail() {
        show(ShellFixture.COMPACT)
        compose.onNodeWithContentDescription("Library").assertHeightIsEqualTo(80.dp)
    }

    @Test
    fun a_tab_item_is_a_semantic_button_with_its_label_a_selected_state_and_a_tap_action() {
        show()

        compose
            .onNodeWithContentDescription("Home")
            .assertIsSelected()
            .assert(hasClickAction())
            .assert(SemanticsMatcher("is a button") { it.config.getOrNull(SemanticsProperties.Role) == Role.Button })
        compose.onNodeWithContentDescription("Library").assertIsNotSelected()
        // Its visual children (the icon and the label text) are not in semantics.
        compose.onNodeWithText("Library").assertDoesNotExist()
        assertEquals(
            0,
            compose
                .onAllNodesWithContentDescription("Library")
                .fetchSemanticsNodes()
                .first()
                .children.size,
        )
    }

    @Test
    fun switching_tabs_keeps_every_stack_and_the_state_of_every_screen_alive() {
        show()
        compose.onNodeWithText("inc Home").performClick()
        open("Home", Destination.BookDetails(BOOK))
        compose.onNodeWithText("inc BookDetails 0").performClick()
        compose.onNodeWithText("inc BookDetails 0").performClick()

        tapTab("Library")
        tapTab("Books")
        tapTab("Library")
        tapTab("Home")

        screen("BookDetails 0").assertIsDisplayed()
        compose.onNodeWithText("count BookDetails 0 2").assertIsDisplayed()
        back()
        compose.onNodeWithText("count Home 1").assertIsDisplayed()
    }

    @Test
    fun a_tab_that_is_not_shown_does_not_take_the_back_press() {
        show()
        tapTab("Library")
        open("Library", Destination.SettingsHub)
        tapTab("Home")
        open("Home", Destination.BookDetails(BOOK))

        back()

        screen("Home").assertIsDisplayed()
        tapTab("Library")
        screen("SettingsHub").assertIsDisplayed()
    }

    @Test
    fun a_tap_on_the_current_tab_pops_it_to_its_root_when_it_has_pushed_screens() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        open("BookDetails 0", Destination.SettingsHub)

        tapTab("Home")

        screen("Home").assertIsDisplayed()
        compose.onNodeWithText("reselect Home 0").assertIsDisplayed()
    }

    @Test
    fun a_tap_on_the_current_tab_at_its_root_asks_the_root_screen_to_scroll_to_the_top() {
        show()

        tapTab("Home")
        tapTab("Home")

        compose.onNodeWithText("reselect Home 2").assertIsDisplayed()
        tapTab("Library")
        compose.onNodeWithText("reselect Library 0").assertIsDisplayed()
    }

    @Test
    fun the_stacks_and_the_selected_tab_survive_a_change_of_width() {
        var width by mutableStateOf(ShellFixture.COMPACT)
        compose.setContent { fixture.Shell(width) }
        compose.waitForIdle()
        tapTab("Library")
        open("Library", Destination.SettingsHub)
        compose.onNodeWithText("inc SettingsHub").performClick()

        width = ShellFixture.WIDE
        compose.waitForIdle()

        tab("Library").assertIsSelected()
        compose.onNodeWithText("count SettingsHub 1").assertIsDisplayed()
        width = ShellFixture.COMPACT
        compose.waitForIdle()
        compose.onNodeWithText("count SettingsHub 1").assertIsDisplayed()
        back()
        screen("Library").assertIsDisplayed()
    }

    @Test
    fun the_selected_tab_and_every_stack_are_rebuilt_from_the_saved_routes() {
        val restoration = StateRestorationTester(compose)
        restoration.setContent { fixture.Shell(ShellFixture.COMPACT) }
        compose.waitForIdle()
        open("Home", Destination.BookDetails(BOOK))
        tapTab("Library")
        open("Library", Destination.SettingsHub)
        tapTab("Books")

        restoration.emulateSavedInstanceStateRestore()
        compose.waitForIdle()

        tab("Books").assertIsSelected()
        screen("Browse").assertIsDisplayed()
        val opensBefore = app.opens.size
        tapTab("Library")
        screen("SettingsHub").assertIsDisplayed()
        tapTab("Home")
        screen("BookDetails 0").assertIsDisplayed()
        // Nothing was asked of Rust to rebuild them.
        assertEquals(opensBefore, app.opens.size)
    }

    @Test
    fun a_saved_entry_that_does_not_convert_is_dropped_and_the_root_of_its_tab_shows() {
        show()
        open("Home", Destination.BookDetails(BOOK))
        tapTab("Library")

        compose.runOnUiThread {
            fixture.shell.stacks.tabs[1].navigate(
                com.gatuno.featureapi.route
                    .BookDetailsRoute("not an id"),
            )
        }
        compose.waitForIdle()

        screen("Library").assertIsDisplayed()
        assertEquals(emptyList<Destination>(), app.opens.drop(1))
        tapTab("Home")
        screen("BookDetails 0").assertIsDisplayed()
        assertNull(fixture.screens.contexts["BookDetails ?"])
    }

    @Test
    fun a_destination_shown_outside_the_tabs_covers_the_bar() {
        show()
        open(
            "Home",
            Destination.Reader(
                com.gatuno.core.ids
                    .ChapterId(BOOK.value),
                0u,
            ),
        )

        screen("Reader").assertIsDisplayed()
        tab("Home").assertDoesNotExist()
        back()
        screen("Home").assertIsDisplayed()
        tab("Home").assertIsSelected()
    }
}
