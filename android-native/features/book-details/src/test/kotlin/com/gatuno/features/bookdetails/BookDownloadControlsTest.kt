package com.gatuno.features.bookdetails

import androidx.activity.ComponentActivity
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertHasClickAction
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsEnabled
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.hasProgressBarRangeInfo
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isToggleable
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.longClick
import androidx.compose.ui.test.onAllNodesWithContentDescription
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTouchInput
import com.gatuno.core.ffi.AutomaticDownload
import com.gatuno.core.ffi.BookDetailsAction
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsDownloadAll
import com.gatuno.core.ffi.BookDetailsDownloads
import com.gatuno.core.ffi.BookDetailsNotice
import com.gatuno.core.ffi.BookDetailsOpenable
import com.gatuno.core.ffi.BookDetailsPhase
import com.gatuno.core.ffi.BookDetailsPick
import com.gatuno.core.ffi.BookDetailsRemoval
import com.gatuno.core.ffi.BookDetailsSelection
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.BookDetailsStrip
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ReturnTarget
import com.gatuno.core.ids.UserId
import com.gatuno.featureapi.window.NavigationBarClaims
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

private val OWNER = UserId("7f000000-0000-4000-8000-000000000001")

@Suppress("LongParameterList") // one count of the record each, by name
private fun selection(
    chapters: Int = 1,
    toDownload: Int = 0,
    toPause: Int = 0,
    toResume: Int = 0,
    toRetry: Int = 0,
    removal: BookDetailsRemoval? = null,
) = BookDetailsSelection(
    chapters.toUInt(),
    toDownload.toUInt(),
    toPause.toUInt(),
    toResume.toUInt(),
    toRetry.toUInt(),
    removal,
)

private fun strip(
    phase: BookDetailsPhase,
    action: BookDetailsAction?,
) = BookDetailsStrip(
    downloaded = 12u,
    total = 120u,
    sizeBytes = 412_400_000uL,
    phase = phase,
    filesFinished = 3u,
    filesPlanned = 5u,
    action = action,
)

/** The selection, the summary strip and the options of the book (#580), on a phone. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w390dp-h1400dp")
class BookDownloadControlsTest {
    @get:Rule
    val rule = createAndroidComposeRule<ComponentActivity>()

    private val select get() = text(R.string.book_details_books_select)
    private val download get() = text(R.string.book_details_books_selection_download)
    private val pause get() = text(R.string.book_details_books_selection_pause)
    private val resume get() = text(R.string.book_details_books_selection_resume)
    private val retry get() = text(R.string.book_details_books_selection_retry)
    private val delete get() = text(R.string.book_details_books_selection_delete)
    private val more get() = text(R.string.book_details_books_more_options)
    private val downloadAll get() = text(R.string.book_details_books_download_all)
    private val automatic get() = text(R.string.book_details_books_auto_download)
    private val deleteAll get() = text(R.string.book_details_books_delete_all_downloads)
    private val cancel get() = text(DesignR.string.common_cancel)

    private fun content(
        chapters: List<BookDetailsChapter> = (1..3).map { chapter(it) },
        downloads: BookDetailsDownloads = NoDownloads,
    ) = loaded(details(chapters).copy(downloads = downloads))

    private fun show(state: BookDetailsState = content()) = BookDetailsFixture(state).also { it.show(rule) }

    private fun BookDetailsFixture.move(state: BookDetailsState) {
        this.state = state
        rule.waitForIdle()
    }

    private fun BookDetailsFixture.sent(name: String) =
        screen.script.commands
            .filter { it.name == name }
            .map { it.arguments }

    /** The row of chapter [number], which is a checkbox while chapters are picked. */
    private fun row(number: Int): SemanticsMatcher = hasText("Chapter $number - Part $number")

    private fun click(label: String) {
        rule.onNodeWithText(label).performClick()
        rule.waitForIdle()
    }

    private fun picked(
        vararg numbers: Int,
        count: BookDetailsSelection = selection(numbers.size, toDownload = numbers.size),
    ) = content(
        (1..3).map {
            chapter(it).copy(pick = if (it in numbers) BookDetailsPick.PICKED else BookDetailsPick.UNPICKED)
        },
        NoDownloads.copy(selection = count),
    )

    private val hidden get() = NavigationBarClaims.hidden(rule.activity.window)

    @Test
    fun `a long press and the Select button start a selection, with the chapter and with none`() {
        val fixture = show()

        rule.onNode(row(2)).performTouchInput { longClick() }
        rule.waitForIdle()
        click(select)

        assertEquals(listOf(listOf<Any?>(chapterId(2)), listOf<Any?>(null)), fixture.sent("startSelection"))
        assertEquals(emptyList<Destination>(), fixture.navigator.opened)
    }

    @Test
    fun `a chapter no action fits takes no long press and cannot be picked`() {
        val processing =
            chapter(1).copy(openable = BookDetailsOpenable.PROCESSING, pick = BookDetailsPick.UNAVAILABLE, tap = null)
        val fixture = show(content(listOf(processing, chapter(2))))
        rule.onNode(row(1)).performTouchInput { longClick() }
        assertEquals(emptyList<List<Any?>>(), fixture.sent("startSelection"))

        fixture.move(content(listOf(processing, chapter(2)), NoDownloads.copy(selection = selection(0))))

        rule.onNode(row(1)).assertIsNotEnabled()
        rule.onAllNodes(isToggleable()).assertCountEquals(1)
    }

    @Test
    fun `while chapters are picked a tap on a row picks it, and neither it nor its indicator acts`() {
        val fixture = show(picked(1))

        rule.onNode(row(1)).assertIsOn()
        rule.onNode(row(2)).assertIsOff().performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(chapterId(2))), fixture.sent("toggleSelected"))
        assertEquals(emptyList<Destination>(), fixture.navigator.opened)
        rule.onAllNodesWithContentDescription("Not downloaded", substring = true).assertCountEquals(0)
        rule.onNodeWithText(select).assertDoesNotExist()
        rule.onNodeWithContentDescription(more).assertDoesNotExist()
    }

    @Test
    fun `the top bar counts, picks the loaded chapters and leaves, as Back does`() {
        val fixture = show(picked())
        rule.onNodeWithText("0 selected").assertIsDisplayed()
        fixture.move(picked(1, 2))
        rule.onNodeWithText("2 selected").assertIsDisplayed()

        rule.onNodeWithContentDescription(text(R.string.book_details_books_selection_select_loaded)).performClick()
        rule.onNodeWithContentDescription(text(R.string.book_details_books_selection_close)).performClick()
        rule.runOnUiThread { rule.activity.onBackPressedDispatcher.onBackPressed() }
        rule.waitForIdle()

        assertEquals(1, fixture.sent("selectAll").size)
        assertEquals(2, fixture.sent("clearSelection").size)
        assertEquals(0, fixture.navigator.backs)
    }

    @Test
    fun `the bottom bar of the shell makes way for the actions only while chapters are picked`() {
        val fixture = show()
        assertEquals(false, hidden)

        fixture.move(picked(1))
        assertEquals(true, hidden)

        fixture.move(content())
        assertEquals(false, hidden)
        rule.onNodeWithText(download).assertDoesNotExist()
    }

    @Test
    fun `the actions are those that fit, and Download and Delete are off when they fit none`() {
        val fixture = show(picked(count = selection(0)))
        rule.onNodeWithText(download).assertIsNotEnabled()
        rule.onNodeWithText(delete).assertIsNotEnabled()
        for (label in listOf(pause, resume, retry)) rule.onNodeWithText(label).assertDoesNotExist()

        val all = selection(4, 1, 1, 1, 1, BookDetailsRemoval(1u, 10uL))
        fixture.move(picked(1, count = all))
        val asked =
            listOf(
                download to BookDetailsAction.DOWNLOAD,
                pause to BookDetailsAction.PAUSE,
                resume to BookDetailsAction.RESUME,
                retry to BookDetailsAction.RETRY,
                delete to BookDetailsAction.DELETE,
            )
        for ((label, _) in asked) {
            rule.onNodeWithText(label).assertIsEnabled().assertHasClickAction()
            click(label)
        }

        // One download alone is deleted without a question.
        assertEquals(asked.map { listOf<Any?>(it.second) }, fixture.sent("actOnSelection"))
    }

    @Test
    fun `deleting more than one asks first, with how many and what is freed`() {
        val two = selection(2, removal = BookDetailsRemoval(2u, 98_600_000uL))
        val fixture = show(picked(1, 2, count = two))

        click(delete)
        rule.onNodeWithText("Delete 2 downloads?").assertIsDisplayed()
        rule.onNodeWithText("98.6 MB", substring = true).assertIsDisplayed()
        click(cancel)
        assertEquals(emptyList<List<Any?>>(), fixture.sent("actOnSelection"))

        click(delete)
        rule.onAllNodes(hasText(delete)).assertCountEquals(2)
        rule.onAllNodes(hasText(delete))[1].performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(BookDetailsAction.DELETE)), fixture.sent("actOnSelection"))
        rule.onNodeWithText("Delete 2 downloads?").assertDoesNotExist()
    }

    @Test
    fun `the strip says the book, each phase and what the bar measures, and asks its one action`() {
        val fixture = show()
        val bar = hasProgressBarRangeInfo(ProgressBarRangeInfo(0.6f, 0f..1f))

        for (said in phases) {
            fixture.move(content(downloads = NoDownloads.copy(strip = strip(said.phase, said.action))))
            rule.onNode(hasText("12 of 120 chapters downloaded") and hasText(said.words)).assertExists()
            rule.onAllNodes(bar, useUnmergedTree = true).assertCountEquals(if (said.bar) 1 else 0)
            rule.onAllNodes(hasText("60%")).assertCountEquals(if (said.bar) 1 else 0)
            click(said.button)
            assertEquals(listOf<Any?>(said.action), fixture.sent("actOnBook").last())
        }

        assertEquals(emptyList<Destination>(), fixture.navigator.opened)
    }

    @Suppress("LongParameterList") // a row of the table below
    private class Said(
        val phase: BookDetailsPhase,
        val words: String,
        val button: String,
        val action: BookDetailsAction,
        val bar: Boolean = true,
    )

    private val phases =
        listOf(
            Said(BookDetailsPhase.Downloading(3u), "Downloading 3 chapters", "Pause all", BookDetailsAction.PAUSE),
            Said(
                BookDetailsPhase.WaitingForUnmeteredNetwork(3u),
                "3 chapters waiting for Wi-Fi",
                "Pause all",
                BookDetailsAction.PAUSE,
            ),
            Said(
                BookDetailsPhase.WaitingForConnection(1u),
                "1 chapter waiting for connection",
                "Pause all",
                BookDetailsAction.PAUSE,
            ),
            Said(
                BookDetailsPhase.Paused(3u),
                "412.4 MB · 3 chapters paused",
                "Resume",
                BookDetailsAction.RESUME,
                bar = false,
            ),
            Said(
                BookDetailsPhase.Failed(2u),
                "412.4 MB · 2 chapters failed",
                "Try again (2)",
                BookDetailsAction.RETRY,
                bar = false,
            ),
        )

    @Test
    fun `a book all downloaded has no action and no bar, and a tap on the strip opens the downloads`() {
        val done = strip(BookDetailsPhase.Done, action = null)
        val fixture = show(content(downloads = NoDownloads.copy(strip = done)))

        rule.onNodeWithText("412.4 MB on this device").assertExists()
        rule.onAllNodes(hasText("Pause all")).assertCountEquals(0)
        click("12 of 120 chapters downloaded")

        assertEquals(listOf<Destination>(Destination.Library), fixture.navigator.opened)
        assertEquals(emptyList<List<Any?>>(), fixture.sent("actOnBook"))
    }

    @Test
    fun `a book with no download has no strip`() {
        show()

        rule
            .onAllNodes(hasText("downloaded", substring = true) and hasText("chapters", substring = true))
            .assertCountEquals(0)
    }

    private fun openOptions() {
        rule.onNodeWithContentDescription(more).performClick()
        rule.waitForIdle()
    }

    @Test
    fun `the options offer Download all, and Delete all only when there is something, each one item`() {
        val fixture = show()
        openOptions()
        rule.onNodeWithText(deleteAll).assertDoesNotExist()
        rule
            .onNode(hasText(downloadAll) and hasText(text(R.string.book_details_books_download_all_subtitle)))
            .assertHasClickAction()
            .performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(BookDetailsAction.DOWNLOAD)), fixture.sent("actOnBook"))
        rule.onNodeWithText(downloadAll).assertDoesNotExist()
    }

    @Test
    fun `offline Download all is off and says why, and while the list is read it is off`() {
        val fixture = show(content(downloads = NoDownloads.copy(downloadAll = BookDetailsDownloadAll.NEEDS_SERVER)))
        openOptions()

        rule
            .onNode(hasText(downloadAll) and hasText("Needs a connection to the server"))
            .assertIsNotEnabled()

        fixture.move(content(downloads = NoDownloads.copy(downloadAll = BookDetailsDownloadAll.LISTING)))
        rule.onNodeWithText(downloadAll).assertIsNotEnabled()
        assertEquals(emptyList<List<Any?>>(), fixture.sent("actOnBook"))
    }

    @Test
    fun `offline a chapter can still be queued`() {
        val fixture = show(content(downloads = NoDownloads.copy(downloadAll = BookDetailsDownloadAll.NEEDS_SERVER)))

        rule.onNodeWithContentDescription("Not downloaded, Chapter 1").performClick()
        rule.waitForIdle()

        assertEquals(listOf(listOf<Any?>(chapterId(1), BookDetailsAction.DOWNLOAD)), fixture.sent("actOnChapter"))
    }

    @Test
    fun `Delete all says how many and the size, and asks before it deletes`() {
        val removal = BookDetailsRemoval(17u, 498_200_000uL)
        val fixture = show(content(downloads = NoDownloads.copy(removal = removal)))
        openOptions()
        rule.onNode(hasText(deleteAll) and hasText("17 chapters · 498.2 MB")).performClick()
        rule.waitForIdle()

        rule.onNodeWithText(text(R.string.book_details_books_delete_all_title)).assertIsDisplayed()
        assertEquals(emptyList<List<Any?>>(), fixture.sent("actOnBook"))
        click(delete)

        assertEquals(listOf(listOf<Any?>(BookDetailsAction.DELETE)), fixture.sent("actOnBook"))
    }

    @Test
    fun `the switch asks the object and moves when it says so`() {
        val fixture = show()
        openOptions()
        val switch = hasText(automatic) and isToggleable()
        rule.onNode(switch).assertIsOff().performClick()
        rule.waitForIdle()
        rule.onNode(switch).assertIsOff()

        fixture.move(content(downloads = NoDownloads.copy(automatic = AutomaticDownload.ENABLED)))
        rule.onNode(switch).assertIsOn().performClick()
        rule.waitForIdle()

        val asked = listOf(AutomaticDownload.ENABLED, AutomaticDownload.DISABLED)
        assertEquals(asked.map { listOf<Any?>(it) }, fixture.sent("setAutomaticDownload"))
    }

    @Test
    fun `a guest who turns the switch on is asked to sign in, over the page and not under the sheet`() {
        val fixture = show()
        openOptions()
        rule.onNode(hasText(automatic) and isToggleable()).performClick()

        fixture.move(content(downloads = NoDownloads.copy(notice = BookDetailsNotice.SignInNeeded)))

        rule.onNodeWithText(downloadAll).assertDoesNotExist()
        click(text(R.string.book_details_books_download_sign_in))
        val signIn = Destination.SignIn(ReturnTarget.BookDetails(BOOK))
        assertEquals(listOf<Destination>(signIn), fixture.navigator.opened)
    }

    @Test
    fun `a selection is given back to the object that follows a recreation, with its owner`() {
        val restoration = StateRestorationTester(rule)
        val fixture = BookDetailsFixture(content())
        var over: BookDetailsState? = null
        fixture.show(rule) { screen ->
            restoration.setContent {
                screen()
                // What the object of a new process shows: nothing picked.
                DisposableEffect(Unit) { onDispose { over?.let { fixture.state = it } } }
            }
        }
        fixture.screen.owner = OWNER
        fixture.move(picked(2, 3))
        over = content()

        restoration.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        val restored = fixture.sent("restoreSelection").single()
        assertEquals(listOf<Any?>(OWNER, listOf(chapterId(2), chapterId(3))), restored)
    }

    @Test
    fun `a recreation keeps a chapter picked whose page is not loaded again yet`() {
        val restoration = StateRestorationTester(rule)
        val fixture = BookDetailsFixture(content())
        var over: BookDetailsState? = null
        fixture.show(rule) { screen ->
            restoration.setContent {
                screen()
                DisposableEffect(Unit) { onDispose { over?.let { fixture.state = it } } }
            }
        }
        fixture.move(picked(1, 3))
        // Only the first page is there, and it shows what the object picked of it.
        fixture.move(
            content(
                listOf(chapter(1).copy(pick = BookDetailsPick.PICKED)),
                NoDownloads.copy(selection = selection(1)),
            ),
        )
        over = content()

        restoration.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        val chapters = fixture.sent("restoreSelection").single()[1]
        assertEquals(listOf(chapterId(3), chapterId(1)), chapters)
    }

    @Test
    fun `a selection that was left is not given back`() {
        val restoration = StateRestorationTester(rule)
        val fixture = BookDetailsFixture(content())
        fixture.show(rule) { restoration.setContent(it) }
        fixture.move(picked(1))
        fixture.move(content())

        restoration.emulateSavedInstanceStateRestore()
        rule.waitForIdle()

        assertEquals(emptyList<List<Any?>>(), fixture.sent("restoreSelection"))
    }

    @Test
    fun `the selection, the sheet and the question of a user are not there for the next one`() {
        val two = selection(2, removal = BookDetailsRemoval(2u, 10uL))
        val fixture = show(picked(1, 2, count = two))
        click(delete)
        fixture.books.first = content()

        fixture.move(SessionEnded)

        assertEquals(2, fixture.books.screens.size)
        assertEquals(emptyList<String>(), fixture.commands.filter { it == "restoreSelection" })
        rule.onNodeWithText("Delete 2 downloads?").assertDoesNotExist()
        assertEquals(false, hidden)
    }
}
