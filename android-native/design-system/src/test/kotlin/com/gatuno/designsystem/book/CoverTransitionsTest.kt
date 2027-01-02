package com.gatuno.designsystem.book

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.hasTestTag
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performClick
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.width
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.molecules.book.BookCoverCard
import com.gatuno.designsystem.components.molecules.book.BookSummary
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private val BOOK = BookId("00000000-0000-4000-8000-000000000001")
private val COVER = ImageResource.Cover(BOOK, "https://example.com/1.png")
private const val DETAILS = "details"
private const val CARDS = "cards"

/** The cover moves from the card that was tapped to the details, and back to that card (`BOOK-C12`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h800dp")
class CoverTransitionsTest {
    @get:Rule
    val rule = createComposeRule()

    private lateinit var controller: NavHostController
    private var seen: CoverTransitions? = null

    /** The same book in two rows, as the home has it: the second is 100 dp wide at the end. */
    @Composable
    private fun Cards() {
        Column(Modifier.fillMaxSize()) {
            Card("first", Alignment.Start, 60.dp)
            Card("second", Alignment.End, 100.dp)
        }
    }

    @Composable
    private fun Card(
        place: String,
        align: Alignment.Horizontal,
        width: Dp,
    ) {
        Column(Modifier.size(400.dp, 200.dp), horizontalAlignment = align) {
            Box(Modifier.size(width, width * 3 / 2)) {
                BookCoverCard(BookSummary("Book", null, COVER, spot = CoverSpot(BOOK, place)), onClick = {
                    controller.navigate(DETAILS)
                })
            }
        }
    }

    @Composable
    private fun Details() {
        seen = LocalCoverTransitions.current
        Box(Modifier.fillMaxSize()) {
            Box(
                Modifier
                    .offset(100.dp, 500.dp)
                    .detailsCover(BOOK)
                    .testTag("cover")
                    .size(200.dp, 300.dp),
            )
        }
    }

    @Composable
    private fun Host() {
        controller = rememberNavController()
        GatunoTheme(ThemeChoice.Light, false) {
            CoverTransitionLayout {
                NavHost(controller, startDestination = CARDS) {
                    composable(CARDS) { entry -> CoverTransitionPage(entry.id, this) { Cards() } }
                    composable(DETAILS) { entry -> CoverTransitionPage(entry.id, this) { Details() } }
                }
            }
        }
    }

    private fun card(index: Int) = rule.onAllNodesWithContentDescription("Book")[index]

    private fun frames(count: Int) = repeat(count) { rule.mainClock.advanceTimeByFrame() }

    private val cover get() = rule.onNodeWithTag("cover").getBoundsInRoot()

    @Test
    fun `the cover leaves from the card that was tapped and ends in the details`() {
        rule.setContent { Host() }
        rule.waitForIdle()
        rule.mainClock.autoAdvance = false

        card(1).performClick()
        rule.waitUntil {
            rule.mainClock.advanceTimeByFrame()
            rule.onAllNodes(hasTestTag("cover")).fetchSemanticsNodes().isNotEmpty()
        }
        frames(2)
        val start = cover
        assertTrue(
            "$start is near the second card",
            start.top in 190.dp..260.dp && start.width < 130.dp && start.left > 250.dp,
        )

        rule.mainClock.autoAdvance = true
        rule.waitForIdle()
        assertEquals(200f, cover.width.value, 1f)
        assertEquals(500f, cover.top.value, 1f)
        assertEquals(COVER, seen?.coverOf(BOOK))
    }

    @Test
    fun `back ends in the card, and the card is where it was`() {
        rule.setContent { Host() }
        val before = card(1).getBoundsInRoot()
        card(1).performClick()
        rule.waitForIdle()

        rule.runOnUiThread { controller.popBackStack() }
        rule.waitForIdle()

        assertEquals(before, card(1).getBoundsInRoot())
        rule.onNodeWithTag("cover").assertDoesNotExist()
    }

    @Test
    fun `a recreation remembers the card and not its cover`() {
        val tester = StateRestorationTester(rule)
        tester.setContent { Host() }
        card(1).performClick()
        rule.waitForIdle()
        val key = seen?.keyOfDetails(BOOK)

        tester.emulateSavedInstanceStateRestore()

        assertEquals("second", key?.place)
        assertEquals(key, seen?.keyOfDetails(BOOK))
        assertNull(seen?.coverOf(BOOK))
    }

    @Test
    fun `details that no card opened keep their cover in place`() {
        rule.setContent { Host() }
        rule.runOnUiThread { controller.navigate(DETAILS) }
        rule.waitForIdle()

        assertNull(seen?.keyOfDetails(BOOK))
        assertEquals(200f, cover.width.value, 1f)
    }
}
