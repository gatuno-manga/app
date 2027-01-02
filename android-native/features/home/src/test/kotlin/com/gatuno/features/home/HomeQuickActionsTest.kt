package com.gatuno.features.home

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.runtime.Composable
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.book.CoverTransitionLayout
import com.gatuno.designsystem.book.CoverTransitionPage
import com.gatuno.designsystem.book.CoverTransitions
import com.gatuno.designsystem.book.LocalCoverTransitions
import com.gatuno.testing.fakes.ANA
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The quick actions of a book of the home rows (`BOOK-G7`). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class HomeQuickActionsTest {
    @get:Rule
    val rule = createComposeRule()

    private val sheet =
        SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, text(DesignR.string.book_actions))

    /** Presses the card of book 21, of the latest updates. */
    private fun pressed(): HomeFixture {
        val fixture = HomeFixture()
        fixture.show(rule)
        val card = hasContentDescription("Book 21, " + text(DesignR.string.book_type_manga))
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(card)
        rule.onNode(card).performTouchInput { longClick() }
        rule.waitForIdle()
        rule.onNode(sheet).assertExists()
        return fixture
    }

    private fun choose(action: Int) {
        rule.onNode(hasClickAction() and hasText(text(action))).performClick()
        rule.waitForIdle()
        rule.onNode(sheet).assertDoesNotExist()
    }

    @Test
    fun `a long press on a card opens the sheet and downloads its book`() {
        val fixture = pressed()
        choose(DesignR.string.book_actions_download)
        assertEquals(listOf(BookToDownload(bookId(21), ANA.userId)), fixture.bookActions.asked)
    }

    @Test
    fun `open goes where a tap goes`() {
        val fixture = pressed()
        choose(DesignR.string.book_actions_open)
        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(21))), fixture.navigator.opened)
    }

    @Test
    fun `the sheet closes when another user is there`() {
        val fixture = pressed()
        fixture.bookActions.user = AuthState.SignedOut
        rule.waitForIdle()
        rule.onNode(sheet).assertDoesNotExist()
    }

    private var transitions: CoverTransitions? = null

    /** Shows the screen as the shell does, where the covers of its cards can move. */
    private fun showWithCovers(show: ((@Composable () -> Unit) -> Unit) -> Unit) =
        show { content ->
            rule.setContent {
                CoverTransitionLayout {
                    AnimatedVisibility(visible = true) {
                        CoverTransitionPage("page", this) {
                            transitions = LocalCoverTransitions.current
                            content()
                        }
                    }
                }
            }
        }

    @Test
    fun `a tap on a card of a row and Read now give the details the cover`() {
        val fixture = HomeFixture()
        showWithCovers { fixture.show(rule, it) }

        rule.onNodeWithText(text(R.string.home_home_featured_read_now)).performClick()
        val card = hasContentDescription("Book 21, " + text(DesignR.string.book_type_manga))
        rule.onAllNodes(hasScrollToNodeAction()).onFirst().performScrollToNode(card)
        rule.onNode(card).performClick()

        listOf(1, 21).forEach {
            val cover = ImageResource.Cover(bookId(it), "https://example.com/covers/$it.png")
            assertEquals(cover, transitions?.coverOf(bookId(it)))
        }
    }
}
