package com.gatuno.features.home

import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.BookToDownload
import com.gatuno.core.ffi.Destination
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
        assertEquals(listOf(BookToDownload(bookId(21), ANA.userId, 3u)), fixture.bookActions.asked)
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
}
