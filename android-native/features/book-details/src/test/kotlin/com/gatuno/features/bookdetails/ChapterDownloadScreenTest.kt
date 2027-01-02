package com.gatuno.features.bookdetails

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsConfiguration
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertHeightIsAtLeast
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertWidthIsAtLeast
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performScrollToNode
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.core.ffi.BookDetailsNotice
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.designsystem.download.message
import com.gatuno.testing.assertWhole
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The download indicator of a chapter, its sheets and the messages, on a phone. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h844dp")
class ChapterDownloadScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val full = BookDetailsDownload.Failed(BookDetailsDownloadFailure.STORAGE_FULL)
    private val retry get() = text(R.string.book_details_books_chapter_download_retry)
    private val delete get() = text(R.string.book_details_books_chapter_download_delete)

    private fun show(vararg chapters: BookDetailsChapter) =
        BookDetailsFixture(loaded(details(chapters.toList()))).also { it.show(rule) }

    private fun scrollTo(matcher: SemanticsMatcher) = rule.onNode(hasScrollToNodeAction()).performScrollToNode(matcher)

    /** The indicator of chapter 1, which says [state]. */
    private fun indicator(state: String): SemanticsMatcher = hasContentDescription("$state, Chapter 1")

    private fun tap(state: String) {
        scrollTo(indicator(state))
        rule.onNode(indicator(state)).performClick()
        rule.waitForIdle()
    }

    private fun BookDetailsFixture.asked() =
        screen.script.commands
            .filter { it.name == "actOnChapter" }
            .map { it.arguments }

    private fun asks(
        state: BookDetailsDownload,
        label: String,
        action: BookDetailsAction,
    ) = Triple(state, label, action)

    private val states =
        listOf(
            asks(BookDetailsDownload.NotDownloaded, "Not downloaded", BookDetailsAction.DOWNLOAD),
            asks(BookDetailsDownload.Queued, "Queued", BookDetailsAction.PAUSE),
            asks(BookDetailsDownload.Running(2u, 5u), "Downloading 40%", BookDetailsAction.PAUSE),
            asks(BookDetailsDownload.WaitingForUnmeteredNetwork, "Waiting for Wi-Fi", BookDetailsAction.PAUSE),
            asks(BookDetailsDownload.WaitingForConnection, "Waiting for connection", BookDetailsAction.PAUSE),
            asks(BookDetailsDownload.Paused, "Paused", BookDetailsAction.RESUME),
        )

    @Test
    fun `each state has its words in the row, its label and what a tap does`() {
        val fixture = show(chapter(1))
        for ((state, label, action) in states) {
            fixture.state = loaded(details(listOf(chapter(1).with(state))))
            tap(label)

            val hint = SemanticsMatcher("does $action") { clickLabel(it.config) == action.name.lowercase() }
            rule
                .onNode(indicator(label) and hint)
                .assertHasClickAction()
                .assertWidthIsAtLeast(48.dp)
                .assertHeightIsAtLeast(48.dp)
            val words = if (state == BookDetailsDownload.NotDownloaded) 0 else 1
            rule.onAllNodesWithText(label).assertCountEquals(words)
            assertEquals(listOf(chapterId(1), action), fixture.asked().last())
        }
        assertEquals(states.size, fixture.asked().size)
        assertEquals(emptyList<Destination>(), fixture.navigator.opened)
    }

    private fun clickLabel(config: SemanticsConfiguration): String? = config.getOrNull(SemanticsActions.OnClick)?.label

    @Test
    fun `the words are beside the reading state, in the one item of the row`() {
        show(chapter(1).with(BookDetailsDownload.Done))
        val row = hasText("Chapter 1 - Part 1") and hasText("Unread") and hasText("Downloaded")

        scrollTo(row)

        rule.onNode(row).assertIsDisplayed()
    }

    @Test
    fun `a chapter with no indicator of the core has none, and one not ready with a download has it`() {
        val processing = chapter(1).copy(openable = BookDetailsOpenable.PROCESSING)
        val fixture = show(processing.copy(tap = null))
        val any = hasContentDescription("Chapter 1", substring = true)
        scrollTo(hasText("Chapter 1 - Part 1"))
        rule.onNode(any).assertDoesNotExist()

        fixture.state = loaded(details(listOf(processing.with(BookDetailsDownload.Done))))

        rule.onNode(hasText("Chapter 1 - Part 1")).assertIsNotEnabled()
        tap("Downloaded")
        rule.onNodeWithText(delete).assertIsDisplayed()
    }

    @Test
    fun `a failed chapter opens its reason, with Try again and Delete`() {
        val fixture = show(chapter(1).with(full))
        tap("Failed")
        rule.onNode(hasText("Chapter 1 - Part 1") and isHeading()).assertIsDisplayed()
        rule.onNodeWithText(text(DesignR.string.downloads_error_storage_full)).assertIsDisplayed()
        assertEquals(emptyList<List<Any?>>(), fixture.asked())

        rule.onNodeWithText(retry).performClick()
        rule.waitForIdle()
        assertEquals(listOf(listOf<Any?>(chapterId(1), BookDetailsAction.RETRY)), fixture.asked())
        rule.onNodeWithText(retry).assertDoesNotExist()

        tap("Failed")
        rule.onNodeWithText(delete).performClick()
        rule.waitForIdle()
        assertEquals(listOf<Any?>(chapterId(1), BookDetailsAction.DELETE), fixture.asked().last())
        rule.onNodeWithText(delete).assertDoesNotExist()
    }

    @Test
    fun `a chapter the account may not open says so and can be tried again`() {
        val fixture = show(chapter(1).with(BookDetailsDownload.Failed(BookDetailsDownloadFailure.NO_ACCESS)))

        tap("Failed")
        rule.onNodeWithText("You don't have access to this chapter.").assertIsDisplayed()
        rule.onNodeWithText(retry).performClick()
        rule.waitForIdle()
        assertEquals(listOf(listOf<Any?>(chapterId(1), BookDetailsAction.RETRY)), fixture.asked())
    }

    @Test
    fun `every reason has a text of its own in both languages`() {
        for (language in listOf("en", "pt")) {
            RuntimeEnvironment.setQualifiers("+$language")
            val texts = BookDetailsDownloadFailure.entries.map { text(it.message) }
            assertEquals(texts.toString(), texts.size, texts.distinct().size)
        }
    }

    @Test
    fun `a downloaded chapter opens its size and Delete, and one with no file has no size`() {
        val fixture = show(chapter(1).with(BookDetailsDownload.Done))
        tap("Downloaded")
        rule.onNodeWithText("Downloaded · 34.2 MB").assertIsDisplayed()
        rule.onNodeWithText(retry).assertDoesNotExist()
        rule.onNodeWithText(delete).performClick()
        rule.waitForIdle()
        assertEquals(listOf(listOf<Any?>(chapterId(1), BookDetailsAction.DELETE)), fixture.asked())

        fixture.state = loaded(details(listOf(chapter(1).with(BookDetailsDownload.Done, size = 0uL))))
        tap("Downloaded")
        rule.onNode(hasText("Downloaded ·", substring = true)).assertDoesNotExist()
        rule.onNodeWithText(delete).assertIsDisplayed()
    }

    @Test
    fun `the sheet closes when the chapter is not what it was opened for, and does not come back`() {
        val fixture = show(chapter(1).with(full))
        tap("Failed")

        fixture.state = loaded(details(listOf(chapter(1).with(BookDetailsDownload.Queued))))
        rule.waitForIdle()
        rule.onNodeWithText(delete).assertDoesNotExist()
        fixture.state = loaded(details(listOf(chapter(1).with(full))))
        rule.waitForIdle()

        rule.onNodeWithText(delete).assertDoesNotExist()
    }

    @Test
    fun `the sheet of a user is not there for the next one`() {
        val fixture = show(chapter(1).with(full))
        tap("Failed")
        fixture.books.first = loaded(details(listOf(chapter(1).with(full))))

        fixture.state = SessionEnded
        rule.waitForIdle()

        assertEquals(2, fixture.books.screens.size)
        rule.onNodeWithText(delete).assertDoesNotExist()
    }

    @Test
    fun `after the process was recreated the sheet is there once the chapters are`() {
        val restoration = StateRestorationTester(rule)
        val fixture = BookDetailsFixture(loaded(details(listOf(chapter(1).with(full)))))
        fixture.show(rule) { restoration.setContent(it) }
        tap("Failed")
        fixture.state = BookDetailsState.Loading

        restoration.emulateSavedInstanceStateRestore()
        fixture.state = loaded(details(emptyList(), BookDetailsPaging.Loading))
        rule.waitForIdle()
        rule.onNodeWithText(delete).assertDoesNotExist()
        fixture.state = loaded(details(listOf(chapter(1).with(full))))
        rule.waitForIdle()

        rule.onNodeWithText(delete).assertIsDisplayed()
    }

    private fun BookDetailsFixture.tell(notice: BookDetailsNotice?) {
        state = loaded(details().copy(downloads = NoDownloads.copy(notice = notice)))
        rule.waitForIdle()
    }

    @Test
    fun `the automatic download asks a guest to sign in and come back to this book`() {
        val fixture = show()
        fixture.tell(BookDetailsNotice.SignInNeeded)
        rule.onNodeWithText(text(R.string.book_details_books_download_sign_in_required)).assertIsDisplayed()
        assertEquals(emptyList<String>(), fixture.commands)

        rule.onNodeWithText(text(R.string.book_details_books_download_sign_in)).performClick()
        rule.waitForIdle()

        val signIn = Destination.SignIn(ReturnTarget.BookDetails(BOOK))
        assertEquals(listOf<Destination>(signIn), fixture.navigator.opened)
        assertEquals(listOf("dismissNotice"), fixture.commands)
    }

    private val said get() =
        listOf(
            BookDetailsNotice.ListCutShort(200u, 1200u) to
                text(DesignR.string.book_actions_download_cut_short, 200, 1200),
            BookDetailsNotice.ServerNeeded to text(DesignR.string.book_actions_download_offline),
            BookDetailsNotice.Incomplete(1u) to text(DesignR.string.downloads_action_failed),
            BookDetailsNotice.Shared(ErrorCode.Transient()) to text(DesignR.string.downloads_action_failed),
        )

    @Test
    fun `what an action could not do is said once, and has no action`() {
        rule.mainClock.autoAdvance = false
        val fixture = show()
        val failed = text(DesignR.string.downloads_action_failed)
        said.forEachIndexed { index, (notice, message) ->
            fixture.tell(notice)
            rule.mainClock.advanceTimeBy(1_000)
            rule.onNodeWithText(message).assertIsDisplayed()
            rule.onNodeWithText(text(R.string.book_details_books_download_sign_in)).assertDoesNotExist()
            rule.mainClock.advanceTimeBy(20_000)
            assertEquals(index + 1, fixture.commands.size)
            fixture.tell(null)
        }

        fixture.tell(BookDetailsNotice.Shared(ErrorCode.SessionEnded()))
        rule.mainClock.advanceTimeBy(1_000)
        rule.onNodeWithText(failed).assertDoesNotExist()
        assertEquals(said.size + 1, fixture.commands.size)
    }

    @Test
    @Config(qualifiers = "w320dp-h480dp")
    fun `at font scale 2 the words are whole and both actions of the sheet can be reached`() {
        RuntimeEnvironment.setFontScale(2f)
        show(chapter(1).with(BookDetailsDownload.WaitingForConnection), chapter(2).with(full))
        scrollTo(hasText("Waiting for connection"))
        rule.assertWhole("Waiting for connection")

        scrollTo(hasContentDescription("Failed, Chapter 2"))
        rule.onNodeWithContentDescription("Failed, Chapter 2").performClick()
        rule.waitForIdle()

        rule.onNodeWithText(retry).performScrollTo().assertIsDisplayed()
        rule.onNodeWithText(delete).performScrollTo().assertIsDisplayed()
    }

    @Test
    fun `the dot between the two states is not read`() {
        show(chapter(1).with(BookDetailsDownload.Queued))
        scrollTo(hasText("Queued"))

        val row = rule.onNode(hasText("Queued")).fetchSemanticsNode()
        assertEquals(
            listOf("Chapter 1 - Part 1", "Unread", "Queued"),
            row.config[SemanticsProperties.Text].map { it.text },
        )
    }
}
