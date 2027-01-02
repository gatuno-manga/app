package com.gatuno.features.reader

import android.content.Intent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.material3.Text
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHasNoClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onAllNodesWithTag
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.ReaderPlace
import com.gatuno.core.ffi.ReaderScanGroup
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.StepLimit
import com.gatuno.core.ffi.StepperUnit
import com.gatuno.core.ffi.StepperValue
import com.gatuno.core.ids.LinkTarget
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

private const val ADDRESS = "https://scans.example.org/kitsune"
private val LINKED = ReaderScanGroup("Kitsune Scans", LinkTarget(ADDRESS))
private val PLAIN = ReaderScanGroup("Aurora", null)

/** The credits at the end of a chapter (`READ-C32`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w1200dp-h1200dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class CreditsTest {
    @get:Rule(order = 0)
    val folder = TemporaryFolder()

    @get:Rule(order = 1)
    val rule = createComposeRule()

    private val harness by lazy { ImageReaderHarness(rule, folder.root) }
    private val application get() = ApplicationProvider.getApplicationContext<android.app.Application>()

    private fun opened(
        vararg groups: ReaderScanGroup,
        startPage: Int = 17,
    ) {
        harness.chapter = harness.chapterOf(19, startPage).copy(scanGroups = groups.toList())
        harness.show()
    }

    private fun heading(groups: Int) =
        application.resources.getQuantityString(R.plurals.reader_credits_heading, groups, groups)

    /** As far down as the list goes. */
    private fun end() = repeat(4) { harness.scroll(2_000) }

    private fun linked() =
        rule.onNodeWithContentDescription(application.getString(R.string.reader_credits_link, LINKED.name))

    private fun panels() = rule.onAllNodesWithTag(CREDITS_TAG)

    @Test
    fun a_chapter_with_no_group_has_no_panel_and_no_room_under_its_last_page() {
        opened()
        end()

        panels().assertCountEquals(0)
        assertEquals(800f, harness.boundsOf(18).bottom.value, 0f)
    }

    @Test
    fun one_group_is_named_after_the_last_page() {
        opened(PLAIN)
        end()

        panels().assertCountEquals(1)
        rule.onNodeWithText(stringRes(R.string.reader_credits_title)).assertIsDisplayed()
        rule.onNodeWithText(PLAIN.name).assertIsDisplayed()
        rule
            .onNodeWithContentDescription(heading(1))
            .assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading))
        val panel = rule.onNodeWithTag(CREDITS_TAG).getBoundsInRoot()
        assertEquals(harness.boundsOf(18).bottom.value, panel.top.value, 0f)
    }

    @Test
    fun two_groups_are_counted_and_only_the_one_with_a_link_takes_a_tap() {
        opened(LINKED, PLAIN)
        end()

        rule.onNodeWithContentDescription(heading(2)).assertExists()
        linked()
            .assertHasClickAction()
            .assertHeightIsAtLeast(48.dp)
        rule.onNodeWithText(PLAIN.name).assertHasNoClickAction()
    }

    @Test
    fun a_link_opens_outside_the_app() {
        opened(LINKED)
        end()

        linked().performClick()

        val started = shadowOf(application).nextStartedActivity
        assertEquals(Intent.ACTION_VIEW, started.action)
        assertEquals(ADDRESS, started.dataString)
        assertEquals(0, harness.taps)
    }

    @Test
    fun with_no_app_for_a_link_the_reader_stays() {
        shadowOf(application).checkActivities(true)
        opened(LINKED)
        end()

        linked().performClick()

        harness.settle()
        assertNull(shadowOf(application).nextStartedActivity)
        linked().assertIsDisplayed()
    }

    @Test
    fun at_the_panel_the_last_page_is_the_one_reported_and_the_panel_is_no_page() {
        harness.framed = true
        opened(LINKED, PLAIN)
        end()

        assertEquals(18, harness.reported.last())
        val show = stringRes(R.string.reader_reading_show_controls)
        rule
            .onNode(SemanticsMatcher(show) { it.config.getOrNull(SemanticsActions.OnClick)?.label == show })
            .performSemanticsAction(SemanticsActions.OnClick)
        rule.onNodeWithText(application.getString(R.string.reader_reading_page_progress, 19, 19, 100)).assertExists()
    }

    @Test
    fun a_short_last_page_is_current_once_its_own_end_is_on_the_screen() {
        harness.chapter =
            harness.chapterOf(19, startPage = 16).let { chapter ->
                val short = chapter.pages.last().copy(height = 100u)
                chapter.copy(pages = chapter.pages.dropLast(1) + short, scanGroups = listOf(LINKED))
            }
        harness.sizes[18] = Size(400, 100)
        harness.show()

        // Down into the panel, which is measured then, and back to where the end of page 18 is the
        // bottom of the screen. Page 17 crosses the middle there.
        end()
        harness.scroll(-(800 - harness.boundsOf(18).bottom.value).toInt())

        assertEquals(800f, harness.boundsOf(18).bottom.value, 0f)
        assertEquals(18, harness.reported.last())
    }

    @Test
    fun the_panel_does_not_zoom_with_the_pages() {
        opened(LINKED)
        end()
        val before = rule.onNodeWithTag(CREDITS_TAG).getBoundsInRoot()

        rule.runOnUiThread { harness.zoom.set(2f) }
        harness.settle()
        end()

        val after = rule.onNodeWithTag(CREDITS_TAG).getBoundsInRoot()
        assertEquals(before.right - before.left, after.right - after.left)
        assertEquals(before.bottom - before.top, after.bottom - after.top)
        assertEquals(before.left, after.left)
    }

    @Test
    fun a_turn_of_the_screen_at_the_panel_stays_there() {
        // A screen so low that its middle is in the panel at the end: that is what a turn keeps.
        harness.height = 300
        opened(LINKED)
        end()

        rule.runOnUiThread {
            harness.width = 800
            harness.height = 400
        }
        harness.settle()

        linked().assertIsDisplayed()
    }

    @Test
    fun a_screen_built_again_at_the_panel_stays_there() {
        val restoration =
            androidx.compose.ui.test.junit4
                .StateRestorationTester(rule)
        harness.chapter = harness.chapterOf(19, startPage = 17).copy(scanGroups = listOf(LINKED))
        restoration.setContent { harness.Content() }
        harness.settle()
        end()
        val before = rule.onNodeWithTag(CREDITS_TAG).getBoundsInRoot()

        restoration.emulateSavedInstanceStateRestore()
        harness.settle()

        assertEquals(before.top, rule.onNodeWithTag(CREDITS_TAG).getBoundsInRoot().top)
    }

    private fun text(
        blocks: Int,
        start: ReaderPlace = ReaderPlace(0u, 0u.toUShort()),
    ) = TextReaderHarness(
        rule,
        ReaderState.Loaded(textChapter(paragraphs(blocks), start).copy(scanGroups = listOf(PLAIN))),
    )

    @Test
    fun the_credits_are_after_the_last_block_of_a_text_and_the_end_is_still_told() {
        val harness = text(6)
        harness.show()

        repeat(12) { harness.scroll(0.8f) }

        rule.onNodeWithText(PLAIN.name).assertIsDisplayed()
        assertEquals(
            ReaderPlace(5u, 1000u.toUShort()),
            harness.screen.reports
                .last()
                .second,
        )
    }

    @Test
    fun a_text_that_a_smaller_font_brings_whole_onto_the_screen_tells_its_end_with_the_panel_under_it() {
        val harness = text(6)
        harness.preferences.script.state = size(harness, 28u, StepLimit.AT_UPPER)
        harness.footer = { Box(Modifier.height(3_000.dp)) { Text("Credits") } }
        harness.show()
        val opened =
            harness.screen.reports
                .single()
        assertTrue("$opened", opened.second.block < 5u)

        harness.values = size(harness, 14u, StepLimit.AT_LOWER)

        assertEquals(
            ReaderPlace(5u, 1000u.toUShort()),
            harness.screen.reports
                .last()
                .second,
        )
        assertEquals(2, harness.screen.reports.size)
    }

    private fun size(
        harness: TextReaderHarness,
        dp: UByte,
        limit: StepLimit,
    ) = harness.defaults().copy(fontSizeDp = StepperValue(dp, StepperUnit.DENSITY_PIXELS, limit))

    @Test
    fun a_text_that_fits_is_read_to_its_end_also_when_what_is_under_it_does_not() {
        val harness = text(2)
        harness.footer = { Box(Modifier.height(3_000.dp)) { Text("Credits") } }
        harness.show()

        assertEquals(
            listOf(ReaderPlace(0u, 0u.toUShort()) to ReaderPlace(1u, 1000u.toUShort())),
            harness.screen.reports,
        )
    }
}
