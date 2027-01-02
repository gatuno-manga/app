package com.gatuno.features.library

import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assert
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isHeading
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollToNode
import androidx.lifecycle.Lifecycle
import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.DownloadsAction
import com.gatuno.core.ffi.DownloadsAttention
import com.gatuno.core.ffi.DownloadsNotice
import com.gatuno.core.ffi.DownloadsOffers
import com.gatuno.core.ffi.DownloadsOthers
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsPhase
import com.gatuno.core.ffi.DownloadsRoom
import com.gatuno.core.ffi.DownloadsSort
import com.gatuno.core.ffi.DownloadsStanding
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.core.ffi.ProfileSummary
import com.gatuno.core.ffi.ProfileSummaryListener
import com.gatuno.core.ffi.Subscription
import com.gatuno.designsystem.components.molecules.LocalOfflineBannerClaims
import com.gatuno.designsystem.components.molecules.OfflineBannerClaims
import com.gatuno.featureapi.route.LibraryRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeAccount
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import com.gatuno.designsystem.R as DesignR

/** The downloads page over the fake core, asserted on semantics (#986). */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h900dp")
class LibraryScreenTest {
    @get:Rule
    val rule = createComposeRule()

    private val all = DownloadsOffers(pause = 3u, resume = 2u, retry = 1u)

    private fun show(
        state: DownloadsPageState,
        profile: ProfileSummary = ProfileSummary.Guest,
    ) = LibraryFixture(state, profile).also { it.show(rule) }

    private fun tap(text: String) {
        rule.onNode(hasText(text) and hasClickAction()).performClick()
        rule.waitForIdle()
    }

    private fun options(number: Int) {
        rule.onNodeWithContentDescription("Downloads of Book $number").performClick()
        rule.waitForIdle()
    }

    private fun assertShown(vararg texts: String) =
        texts.forEach { rule.onNode(hasText(it, substring = true)).assertIsDisplayed() }

    @Test
    fun `offline, the strip says that what is downloaded stays, only while the page is on screen`() {
        val claims = OfflineBannerClaims()
        val fixture = LibraryFixture(loaded(content(book(1))))
        fixture.show(rule) { content ->
            rule.setContent { CompositionLocalProvider(LocalOfflineBannerClaims provides claims, content) }
        }

        assertEquals("Offline: what is downloaded stays here", claims.message?.let(::stringRes))

        rule.runOnUiThread { fixture.lifecycle.move(Lifecycle.State.CREATED) }
        rule.waitForIdle()
        assertNull(claims.message)
    }

    @Test
    @Config(qualifiers = "pt")
    fun `the words of the strip are the frame's in Portuguese`() {
        assertEquals("Offline: o que está baixado continua aqui", stringRes(R.string.library_offline_banner))
    }

    @Test
    fun `a row is one item that says the title, the counts, the size and the state, and opens the book`() {
        val fixture = show(loaded(content(book(1, DownloadsStanding.Downloading(3u)))))
        val row =
            hasText("Book 1") and hasText("7 of 10 chapters · 100 MB") and hasText("Downloading 3") and hasClickAction()

        rule
            .onNode(row)
            .assertIsDisplayed()
            .assert(SemanticsMatcher.expectValue(SemanticsProperties.Role, Role.Button))
            .performClick()

        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(1))), fixture.navigator.opened)
        // The button of its options is named after it, and is another item.
        rule.onNode(hasContentDescription("Downloads of Book 1") and hasClickAction()).assertIsDisplayed()
    }

    @Test
    fun `every standing has words`() {
        val standings =
            mapOf(
                DownloadsStanding.Downloading(3u) to "Downloading 3",
                DownloadsStanding.Queued(4u) to "4 queued",
                DownloadsStanding.WaitingForUnmeteredNetwork(5u) to "5 waiting for Wi-Fi",
                DownloadsStanding.WaitingForConnection(6u) to "6 waiting for connection",
                DownloadsStanding.Failed(1u) to "1 failed",
                DownloadsStanding.Paused(2u) to "2 paused",
            )
        val fixture = show(loaded(content(book(1))))
        standings.forEach { (standing, words) ->
            fixture.state = loaded(content(book(1, standing)))
            rule.waitForIdle()
            rule.onNode(hasText("Book 1") and hasText(words)).assertIsDisplayed()
        }
    }

    @Test
    fun `the space says what is used, what is free and which books take the most`() {
        val page = content(book(1), book(2))
        val space = page.space.copy(others = DownloadsOthers(books = 9u, bytes = 3_200_000_000uL))
        val fixture = show(loaded(page.copy(space = space)))
        rule.onNode(isHeading() and hasText("200 MB in downloads")).assertIsDisplayed()
        assertShown("5 GB free on this device", "Book 1 · 100 MB", "9 other books · 3.2 GB", "2 books")

        val low = space.copy(freeBytes = 240_000_000uL, room = DownloadsRoom.LOW)
        fixture.state = loaded(page.copy(space = low))
        assertShown("Only 240 MB free on this device")
    }

    @Test
    fun `what runs says how far it is, and Pause all pauses everything`() {
        val fixture = show(loaded(content(book(1), now = running(48))))
        assertShown("Downloading 3 chapters", "11 queued, from 2 books", "48 of 80 files", "60%")

        tap("Pause all")

        assertEquals(listOf(listOf<Any?>(DownloadsAction.PAUSE)), fixture.asked())
    }

    @Test
    fun `what waits says for what, with no bar, and what is paused offers Resume`() {
        val waiting =
            running(0).copy(phase = DownloadsPhase.WAITING_FOR_UNMETERED_NETWORK, behind = 0u, planned = 0u)
        val fixture = show(loaded(content(book(1), now = waiting)))
        assertShown("3 chapters waiting", "From 2 books", "Waiting for Wi-Fi")
        rule.onNode(hasText("%", substring = true)).assertDoesNotExist()
        rule.onNode(SemanticsMatcher.keyIsDefined(SemanticsProperties.ProgressBarRangeInfo)).assertDoesNotExist()

        fixture.state = loaded(content(book(1), now = waiting.copy(phase = DownloadsPhase.PAUSED)))
        rule.waitForIdle()
        assertShown("3 chapters paused")
        tap("Resume")

        assertEquals(listOf(listOf<Any?>(DownloadsAction.RESUME)), fixture.asked())
    }

    @Test
    fun `what failed says of which book and why, and Try again tries all of it`() {
        val failed = DownloadsAttention(2u, 1u, "Hikari", BookDetailsDownloadFailure.TIMED_OUT)
        val fixture = show(loaded(content(book(1), attention = failed)))
        assertShown("Needs attention", "2 chapters failed", "Hikari: the server took too long to answer.")
        tap("Try again (2)")
        assertEquals(listOf(listOf<Any?>(DownloadsAction.RETRY)), fixture.asked())

        fixture.state = loaded(content(book(1), attention = ATTENTION))
        rule.waitForIdle()
        assertShown("From 2 books")
        val full = failed.copy(reason = BookDetailsDownloadFailure.STORAGE_FULL)
        fixture.state = loaded(content(book(1), attention = full))
        rule.waitForIdle()
        rule.onNodeWithText(stringRes(DesignR.string.downloads_error_storage_full)).assertIsDisplayed()
    }

    @Test
    fun `the options of a book are those that fit it, and each asks for that book`() {
        val fixture = show(loaded(content(book(1, DownloadsStanding.Downloading(3u), all), book(2))))
        val rows = listOf("Pause downloads", "Resume downloads", "Try again")
        rows.forEach {
            options(1)
            tap(it)
        }
        val actions = listOf(DownloadsAction.PAUSE, DownloadsAction.RESUME, DownloadsAction.RETRY)
        assertEquals(actions.map { listOf<Any?>(bookId(1), it) }, fixture.asked())

        options(2)
        rows.forEach { rule.onNodeWithText(it).assertDoesNotExist() }
        tap("Open book")
        assertEquals(listOf<Destination>(Destination.BookDetails(bookId(2))), fixture.navigator.opened)
    }

    @Test
    fun `deleting the downloads of a book asks first and says what it frees`() {
        val fixture = show(loaded(content(book(1), book(2))))
        options(1)
        tap("Delete the downloads of the book")
        rule.onNode(isHeading() and hasText("Delete the downloads of Book 1?")).assertIsDisplayed()
        assertShown("8 chapters leave this device and free 100 MB")
        tap("Cancel")
        assertEquals(emptyList<List<Any?>>(), fixture.asked())

        options(1)
        tap("Delete the downloads of the book")
        tap("Delete")

        assertEquals(listOf(listOf<Any?>(bookId(1), DownloadsAction.DELETE)), fixture.asked())
        rule.onNodeWithText("Delete the downloads of Book 1?").assertDoesNotExist()
    }

    @Test
    fun `deleting everything asks first, and the options lead to the network rules`() {
        val fixture = show(loaded(content(book(1), book(2))))
        val open = {
            rule.onNodeWithContentDescription("Download options").performClick()
            rule.waitForIdle()
        }
        open()
        assertShown("2 books · 200 MB")
        tap("Network for downloads")
        assertEquals(listOf<Destination>(Destination.DownloadRules), fixture.navigator.opened)

        open()
        tap("Delete all downloads")
        assertEquals(emptyList<List<Any?>>(), fixture.asked())
        assertShown("16 chapters leave this device and free 200 MB")
        tap("Delete")
        assertEquals(listOf(listOf<Any?>(DownloadsAction.DELETE)), fixture.asked())
    }

    @Test
    fun `a sheet closes when its book is gone or the user is another`() {
        val fixture = show(loaded(content(book(1), book(2))))
        options(1)
        fixture.state = loaded(content(book(2)))
        rule.waitForIdle()
        rule.onNodeWithText("Open book").assertDoesNotExist()
        fixture.state = loaded(content(book(1), book(2)))
        rule.waitForIdle()
        rule.onNodeWithText("Open book").assertDoesNotExist()
    }

    @Test
    fun `the sorts are radio rows, and the chosen one is asked for and named`() {
        val fixture = show(loaded(content(book(1))))
        rule.onNode(hasText("Sort") and isHeading()).assertDoesNotExist()
        rule.onNodeWithContentDescription("Sort: Largest first").performClick()
        rule.waitForIdle()
        rule.onNode(hasText("Largest first") and isSelected()).assertIsDisplayed()
        tap("Title, A to Z")

        val asked =
            fixture.page.script.commands
                .last { it.name == "setSort" }
        assertEquals(listOf<Any?>(DownloadsSort.TITLE), asked.arguments)
        rule.onNodeWithContentDescription("Sort: Title, A to Z").assertIsDisplayed()
    }

    @Test
    fun `no download is the empty view, which leads to the books`() {
        val fixture = show(loaded(content()))
        assertShown("No chapters downloaded. Download them from the page of a book")
        rule.onNodeWithContentDescription("Download options").assertDoesNotExist()
        tap("Explore books")
        val books = Destination.Browse(LaunchIntent(focus = null, sort = null))
        assertEquals(listOf<Destination>(books), fixture.navigator.opened)
    }

    @Test
    fun `downloads that cannot be read offer Retry, and a page that loads shows nothing of anybody`() {
        val fixture = show(DownloadsPageState.Failed)
        rule.onNodeWithText("Couldn't read the downloads.").assertIsDisplayed()
        tap(stringRes(DesignR.string.error_retry))
        assertEquals(1, fixture.count("retry"))

        fixture.state = DownloadsPageState.Loading
        rule.waitForIdle()
        rule.onAllNodes(hasText("Book", substring = true)).assertCountEquals(0)
    }

    @Test
    fun `a book with no title and no count of chapters shows what its downloads say`() {
        val lost = book(1).copy(title = null, total = null)
        show(loaded(content(lost)))
        rule.onNode(hasText("Untitled book") and hasText("7 chapters · 100 MB")).assertIsDisplayed()
        rule.onNodeWithContentDescription("Downloads of Untitled book").assertIsDisplayed()
    }

    @Test
    fun `what an action did not do is said once`() {
        val fixture = show(loaded(content(book(1))))
        fixture.state = loaded(content(book(1)).copy(notice = DownloadsNotice.Incomplete(2u)))
        rule.waitForIdle()
        rule.onNodeWithText(stringRes(DesignR.string.downloads_action_failed)).assertIsDisplayed()
        rule.mainClock.advanceTimeBy(20_000)
        rule.waitForIdle()
        assertEquals(1, fixture.count("dismissNotice"))
    }

    @Test
    fun `the rows are sorted again when the page comes back, and not before`() {
        val fixture = show(loaded(content(book(1))))
        assertEquals(1, fixture.count("arrange"))
        fixture.state = loaded(content(book(1), now = running(1)))
        rule.waitForIdle()
        assertEquals(1, fixture.count("arrange"))

        rule.runOnIdle { fixture.lifecycle.move(Lifecycle.State.CREATED) }
        rule.runOnIdle { fixture.lifecycle.move(Lifecycle.State.RESUMED) }
        rule.waitForIdle()
        assertEquals(2, fixture.count("arrange"))
    }

    @Test
    fun `a guest has the same page and a sign-in action, and a user their name`() {
        val fixture = show(loaded(content(book(1))))
        rule.onNode(isHeading() and hasText("Library")).assertIsDisplayed()
        rule.onNodeWithContentDescription(stringRes(DesignR.string.common_sign_in)).performClick()
        assertEquals(listOf<Destination>(Destination.SettingsHub), fixture.navigator.opened)

        fixture.account.script.state = ProfileSummary.SignedIn("Ana", null)
        rule.waitForIdle()
        rule.onNode(hasContentDescription("Ana", substring = true)).assertIsDisplayed()
    }

    @Test
    fun `a core that refuses the profile leaves the downloads`() {
        val fixture = LibraryFixture(loaded(content(book(1))))
        fixture.core.account =
            object : FakeAccount() {
                override fun subscribeProfileSummary(listener: ProfileSummaryListener): Subscription =
                    throw ErrorCode.ChangingServer()
            }
        fixture.show(rule)
        rule.onNodeWithText("Book 1").assertIsDisplayed()
    }

    @Test
    fun `it closes the object when the entry leaves the back stack`() {
        val fixture = LibraryFixture(loaded(content()))
        val model = LibraryViewModel(fixture.core, screenInputsOf(LibraryRoute))
        assertClosesItsHandles(model, fixture.page.script)
        assertEquals(0, fixture.account.script.subscriptionCount)
    }

    @Test
    @Config(qualifiers = "w1200dp-h900dp")
    fun `on a wide window the cards stay beside the books that scroll`() {
        val books = (1..60).map { book(it) }.toTypedArray()
        show(loaded(content(*books, now = running(1))))
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Book 60"))
        assertShown("Book 60", "6 GB in downloads", "Pause all")
    }

    @Test
    @Config(qualifiers = "pt-w400dp-h1200dp")
    fun `the page is in Portuguese on a Portuguese device`() {
        val failed = DownloadsAttention(2u, 1u, "Hikari", BookDetailsDownloadFailure.TIMED_OUT)
        show(loaded(content(book(1, DownloadsStanding.Paused(5u)), now = running(48), attention = failed)))
        assertShown("Biblioteca", "Baixando 3 capítulos", "11 na fila, de 2 livros", "48 de 80 arquivos", "1 livro")
        assertShown("Hikari: o servidor demorou demais", "7 de 10 capítulos", "5 pausados")
        rule.onNodeWithContentDescription("Ordenar: Maior primeiro").assertIsDisplayed()
    }

    @Test
    fun `the entry owns no other destination`() {
        assertNull(LibraryFeature().screen(Destination.Home))
        assertNull(LibraryFeature().screen(Destination.SettingsHub))
    }

    private fun openDeleteAll() {
        rule.onNodeWithContentDescription("Download options").performClick()
        rule.waitForIdle()
        tap("Delete all downloads")
    }

    private fun openDeleteBook() {
        options(1)
        tap("Delete the downloads of the book")
    }

    private fun assertNoQuestion() = rule.onNode(hasText("Delete") and hasClickAction()).assertDoesNotExist()

    private fun LibraryFixture.moveTo(next: DownloadsPageState) {
        state = next
        rule.waitForIdle()
    }

    /** Opens a question with [open], and has another user come [between] these states. */
    private fun LibraryFixture.askAndLeave(
        open: () -> Unit,
        between: List<DownloadsPageState>,
    ) {
        val books = content(book(1), book(2))
        moveTo(loaded(books))
        open()
        rule.onNode(hasText("Delete") and hasClickAction()).assertIsDisplayed()

        // The same books, so that only the user tells the two pages apart.
        (between + loaded(books.copy(viewer = BIA))).forEach {
            moveTo(it)
            assertNoQuestion()
        }
        // It is over for good, also when the first user is back.
        moveTo(loaded(books))
        assertNoQuestion()
        assertEquals(emptyList<List<Any?>>(), asked())
    }

    @Test
    fun `a question does not pass to the next user`() {
        val fixture = show(loaded(content()))
        listOf(::openDeleteAll, ::openDeleteBook).forEach {
            fixture.askAndLeave(it, listOf(DownloadsPageState.Loading))
        }
    }

    @Test
    fun `nor when the page of the next user comes with nothing in between`() {
        val fixture = show(loaded(content()))
        listOf(::openDeleteAll, ::openDeleteBook).forEach { fixture.askAndLeave(it, emptyList()) }
    }

    @Test
    fun `a question is there again after the process was recreated, for the same user alone`() {
        val books = content(book(1), book(2))
        val fixture = LibraryFixture(loaded(books))
        val restoration = StateRestorationTester(rule)
        fixture.show(rule) { restoration.setContent(it) }
        openDeleteBook()
        rule.runOnIdle { fixture.state = DownloadsPageState.Loading }
        restoration.emulateSavedInstanceStateRestore()
        rule.runOnIdle { fixture.state = loaded(books) }
        rule.waitForIdle()
        rule.onNodeWithText("Delete the downloads of Book 1?").assertIsDisplayed()

        rule.runOnIdle { fixture.state = DownloadsPageState.Loading }
        restoration.emulateSavedInstanceStateRestore()
        rule.runOnIdle { fixture.state = loaded(books.copy(viewer = BIA)) }
        rule.waitForIdle()
        assertNoQuestion()
    }

    @Test
    fun `an overlay is the same after it was saved`() {
        val overlays =
            listOf(
                LibraryOverlay.Options,
                LibraryOverlay.Sorts,
                LibraryOverlay.DeleteAll,
                LibraryOverlay.BookOptions(bookId(1)),
                LibraryOverlay.DeleteBook(bookId(2)),
            )
        val open = overlays.map { OpenOverlay(it, ULong.MAX_VALUE) }
        assertEquals(open, open.map { OpenOverlay.restored(it.saved()) })
        assertNull(OpenOverlay.restored("Options"))
    }
}
