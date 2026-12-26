package com.gatuno.features.bookdetails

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

    private fun idle() = ShadowLooper.idleMainLooper()

    @Test
    fun `it opens the book of its route and follows its state`() {
        val model = viewModel()
        assertEquals(listOf(BOOK), fixture.books.opened)

        val next = loaded(details(listOf(chapter(9))))
        fixture.state = next
        idle()

        assertEquals(next, model.state.value)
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
        assertEquals(BookDetailsState.Loading, model.state.value)
        before.script.state = loaded()
        idle()
        assertEquals(BookDetailsState.Loading, model.state.value)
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

        assertEquals(loaded(), model.state.value)
    }

    @Test
    fun `a book whose session goes on is not opened again`() {
        viewModel().reopen()
        idle()

        assertEquals(1, fixture.books.screens.size)
    }
}
