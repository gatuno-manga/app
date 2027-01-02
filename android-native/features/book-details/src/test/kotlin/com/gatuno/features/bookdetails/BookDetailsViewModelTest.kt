package com.gatuno.features.bookdetails

import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.BookDetailsRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** The ViewModel of the details: it bridges the object, closes it and opens another after its session. */
@RunWith(RobolectricTestRunner::class)
class BookDetailsViewModelTest {
    private val fixture = BookDetailsFixture()

    private fun viewModel() =
        BookDetailsViewModel(fixture.core, screenInputsOf(BookDetailsRoute(BOOK.value))).also { idle() }

    /** What the object told, put together again. */
    private fun BookDetailsViewModel.stateWithDownloads(): BookDetailsState {
        val (state, _, downloads) = shown.value
        val content = (state as BookDetailsState.Loaded).content
        val chapters =
            content.chapters.map {
                val download = downloads.chapters.getValue(it.chapterId)
                it.copy(download = download.state, tap = download.tap)
            }
        return loaded(content.copy(chapters = chapters, downloads = downloads.book))
    }

    private fun idle() = ShadowLooper.idleMainLooper()

    @Test
    fun `it opens the book of its route and follows its state`() {
        val model = viewModel()
        assertEquals(listOf(BOOK), fixture.books.opened)

        val next = loaded(details(listOf(chapter(9))))
        fixture.state = next
        idle()

        assertEquals(next, model.stateWithDownloads())
    }

    @Test
    fun `it closes the object and ends every subscription when the entry leaves the back stack`() {
        val model = viewModel()

        assertClosesItsHandles(model, fixture.screen.script)

        assertEquals(0, fixture.app.script.subscriptionCount)
        model.send(BookDetailsCommand.More)
        idle()
        assertEquals(emptyList<String>(), fixture.commands)
    }

    @Test
    fun `after the session ended the book is opened again, and both objects are closed at the end`() {
        val model = viewModel()
        val before = fixture.screen
        before.script.state = SessionEnded
        idle()
        fixture.books.first = BookDetailsState.Loading

        model.reopen()
        idle()

        assertEquals(listOf(BOOK, BOOK), fixture.books.opened)
        assertEquals(BookDetailsState.Loading, model.shown.value.state)
        before.script.state = loaded()
        idle()
        assertEquals(BookDetailsState.Loading, model.shown.value.state)
        model.send(BookDetailsCommand.Retry)
        idle()
        assertEquals(emptyList<String>(), before.script.commands.map { it.name })
        assertEquals(listOf("retry"), fixture.commands)
        assertClosesItsHandles(model, before.script, fixture.screen.script)
    }

    @Test
    fun `a core that refuses to open it again leaves the ViewModel able to try later`() {
        val model = viewModel()
        fixture.state = SessionEnded
        idle()
        fixture.books.refusal = ErrorCode.ChangingServer()
        model.reopen()
        idle()
        assertEquals(1, fixture.books.screens.size)

        fixture.books.refusal = null
        model.reopen()
        idle()

        assertEquals(loaded(), model.stateWithDownloads())
    }

    @Test
    fun `a book whose session goes on is not opened again`() {
        viewModel().reopen()
        idle()

        assertEquals(1, fixture.books.screens.size)
    }

    private val start = BookDetailsPrimary.Start(chapterId(1))
    private val reloading = details(emptyList(), BookDetailsPaging.Loading)

    @Test
    fun `the button stays while the chapters load again, and is not kept for another user`() {
        fixture.books.first = loaded(reloading)
        val model = viewModel()
        assertEquals(ReadAction.Pending, model.shown.value.read)
        fixture.state = loaded(details(primary = start))
        idle()
        val button = model.shown.value.read

        fixture.state = loaded(reloading)
        idle()
        assertEquals(button, model.shown.value.read)

        fixture.state = SessionEnded
        idle()
        model.reopen()
        idle()
        assertEquals(ReadAction.Pending, model.shown.value.read)
    }

    @Test
    fun `a book with nothing to open gets no room for a button while it loads again`() {
        fixture.books.first = loaded(details(emptyList()))
        val model = viewModel()

        fixture.state = loaded(reloading)
        idle()

        assertEquals(ReadAction.None, model.shown.value.read)
    }
}
