package com.gatuno.designsystem.components.organisms

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.R
import com.gatuno.designsystem.book.BookActions
import com.gatuno.designsystem.book.Pressed
import com.gatuno.designsystem.components.molecules.book.BookGridCard
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.BRUNO
import com.gatuno.testing.fakes.FakeBookActions
import com.gatuno.testing.stringRes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

private const val LONGER_THAN_A_MESSAGE = 12_000L

private class Driven : LifecycleOwner {
    private val registry = LifecycleRegistry.createUnsafe(this)
    override val lifecycle: Lifecycle get() = registry

    fun move(state: Lifecycle.State) {
        registry.currentState = state
    }
}

/** A card with its quick actions: how the sheet opens, what it lists and what each action does. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class BookActionsHostTest {
    @get:Rule
    val rule = createComposeRule()

    private val fake = FakeBookActions()
    private val scope = CoroutineScope(Dispatchers.Main.immediate)
    private val actions = BookActions(FakeCore().also(fake::install), scope)
    private val lifecycle = Driven().also { it.move(Lifecycle.State.RESUMED) }
    private val opened = mutableListOf<BookId>()

    private val isSheet =
        SemanticsMatcher.expectValue(SemanticsProperties.PaneTitle, stringRes(R.string.book_actions))

    private fun action(name: Int) = rule.onNode(hasText(stringRes(name)) and hasClickAction())

    @After
    fun end() = scope.cancel()

    private fun show() {
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                CompositionLocalProvider(LocalLifecycleOwner provides lifecycle) {
                    BookActionsHost(actions, onOpen = { opened += it }) {
                        BookGridCard(Pressed.card, {}, Modifier, onLongPress = { actions.show(Pressed) })
                    }
                }
            }
        }
    }

    private fun showSheet() {
        show()
        rule.onNodeWithContentDescription("Blue Period, Manga").performSemanticsAction(SemanticsActions.OnLongClick)
        rule.waitForIdle()
        rule.onNode(isSheet).assertExists()
    }

    @Test
    fun `the sheet names the book and has only the actions that exist`() {
        showSheet()
        rule.onNode(isHeading() and hasText("Blue Period")).assertExists()
        rule.onNodeWithText("Manga").assertExists()
        action(R.string.book_actions_open).assertIsEnabled().assertHeightIsAtLeast(48.dp)
        action(R.string.book_actions_download).assertIsEnabled().assertHeightIsAtLeast(48.dp)
        assertEquals(2, rule.onAllNodes(hasClickAction() and hasText("", substring = true)).fetchSemanticsNodes().size)
    }

    @Test
    fun `a guest gets the same sheet`() {
        fake.user = AuthState.SignedOut
        showSheet()
        action(R.string.book_actions_open).assertIsEnabled()
        action(R.string.book_actions_download).assertIsEnabled()
    }

    @Test
    fun `open closes the sheet and opens the book`() {
        showSheet()
        action(R.string.book_actions_open).performClick()
        rule.waitForIdle()
        assertEquals(listOf(Pressed.id), opened)
        rule.onNode(isSheet).assertDoesNotExist()
        assertEquals(0, fake.asked.size)
    }

    @Test
    fun `download closes the sheet and asks for the book`() {
        showSheet()
        action(R.string.book_actions_download).performClick()
        rule.waitForIdle()
        assertEquals(listOf(Pressed.id), fake.asked.map { it.bookId })
        rule.onNode(isSheet).assertDoesNotExist()
        assertEquals(0, opened.size)
    }

    @Test
    fun `offline the download is disabled and says why, and it is back with the server`() {
        fake.connection = Connection.OFFLINE
        showSheet()
        action(R.string.book_actions_download)
            .assertIsNotEnabled()
            // Seen under the label and heard once: it is a text of the row and not a state too.
            .assert(hasText(stringRes(R.string.book_actions_needs_server)))
            .assert(SemanticsMatcher.keyNotDefined(SemanticsProperties.StateDescription))
        action(R.string.book_actions_open).assertIsEnabled()

        fake.connection = Connection.ONLINE
        rule.waitForIdle()
        action(R.string.book_actions_download).assertIsEnabled()
        rule.onNodeWithText(stringRes(R.string.book_actions_needs_server)).assertDoesNotExist()
    }

    @Test
    fun `a sign-out closes the sheet`() {
        showSheet()
        fake.user = AuthState.SignedOut
        rule.waitForIdle()
        rule.onNode(isSheet).assertDoesNotExist()
    }

    @Test
    fun `the sheet is away under the lock cover and back after it`() {
        showSheet()
        rule.runOnIdle { lifecycle.move(Lifecycle.State.CREATED) }
        rule.waitForIdle()
        rule.onNode(isSheet).assertDoesNotExist()
        rule.runOnIdle { lifecycle.move(Lifecycle.State.RESUMED) }
        rule.waitForIdle()
        rule.onNode(isSheet).assertExists()
    }

    private fun message() = rule.onNodeWithText(stringRes(R.string.book_actions_download_offline))

    /** Asks for a download the server cannot list, and leaves the screen in [state] before it is told. */
    private fun failWhile(state: Lifecycle.State) {
        fake.answer {
            lifecycle.move(state)
            throw ErrorCode.Offline()
        }
        showSheet()
        rule.mainClock.autoAdvance = false
        action(R.string.book_actions_download).performClick()
        rule.mainClock.advanceTimeBy(2_000)
    }

    @Test
    fun `a download the server could not list is told once`() {
        failWhile(Lifecycle.State.RESUMED)
        message().assertExists()
        rule.mainClock.advanceTimeBy(LONGER_THAN_A_MESSAGE)
        message().assertDoesNotExist()
        assertNull(actions.notice.value)
    }

    /** As the shell holds a tab that is not shown, and a screen under the lock cover. */
    @Test
    fun `a failure of a screen that is held back waits for the return to it`() {
        failWhile(Lifecycle.State.CREATED)
        rule.mainClock.advanceTimeBy(LONGER_THAN_A_MESSAGE)
        message().assertDoesNotExist()

        rule.runOnUiThread { lifecycle.move(Lifecycle.State.RESUMED) }
        rule.mainClock.advanceTimeBy(1_000)
        message().assertExists()
    }

    @Test
    fun `a message the lock cover cuts short is there again after it`() {
        failWhile(Lifecycle.State.RESUMED)
        message().assertExists()
        rule.runOnUiThread { lifecycle.move(Lifecycle.State.CREATED) }
        rule.mainClock.advanceTimeBy(LONGER_THAN_A_MESSAGE)
        message().assertDoesNotExist()

        rule.runOnUiThread { lifecycle.move(Lifecycle.State.RESUMED) }
        rule.mainClock.advanceTimeBy(1_000)
        message().assertExists()
    }

    @Test
    fun `a message that waits is not shown to the next user`() {
        failWhile(Lifecycle.State.CREATED)
        rule.runOnUiThread {
            fake.user = BRUNO
            lifecycle.move(Lifecycle.State.RESUMED)
        }
        rule.mainClock.advanceTimeBy(1_000)
        message().assertDoesNotExist()
    }
}
