package com.gatuno.features.reader

import androidx.lifecycle.SavedStateHandle
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderContentType
import com.gatuno.core.ffi.ReaderNeighbour
import com.gatuno.core.ffi.ReaderState
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.screenInputs
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeReaderObject
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.fakes.FakeScreenObject.Command
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** Previous and Next chapter on the ViewModel (`READ-C12`, `READ-C29`). */
@RunWith(RobolectricTestRunner::class)
class ReaderViewModelNavigationTest {
    private val reader = FakeReaderObject(ReaderState.Loaded(between()))
    private val core =
        FakeCore().apply {
            reader = this@ReaderViewModelNavigationTest.reader
            preferences = FakeReaderPreferences()
        }
    private val screen get() = reader.screens.single()

    /** The commands after the report of the opening page, which every ViewModel sends first. */
    private val commands get() =
        screen.script.commands
            .drop(1)
            .map { it.name }

    private fun viewModel() = ReaderViewModel(core, screenInputsOf(ReaderRoute(CHAPTER)))

    private val ReaderViewModel.destination get() = leaving.value?.chapterId

    @Test
    fun `next marks the chapter finished and says to leave only once that is done`() {
        val viewModel = viewModel()
        val saving = CompletableDeferred<Unit>()
        screen.finishing = saving

        viewModel.next()

        assertEquals(listOf("markFinished"), commands)
        assertNull(viewModel.destination)
        saving.complete(Unit)
        assertEquals(NEXT, viewModel.destination)
        // What waits is sent as the chapter is left, once its end is stored (`SYNC-C13`).
        assertEquals(listOf("markFinished", "leave"), commands)
    }

    /** Going back from the page a chapter opened at is saved only when that page was told (#941). */
    @Test
    fun `the page the chapter opened at is reported once, and is the saved page, as the one it is moved to`() {
        val saved = SavedStateHandle(mapOf("chapterId" to CHAPTER))

        ReaderViewModel(core, saved.screenInputs<ReaderRoute>())
        assertEquals(11L, saved.get<Long>("page"))
        // The object moves the chapter: after process death it opens there (#943).
        screen.script.state = ReaderState.Loaded(between(startPage = 3))

        assertEquals(listOf(Command("pageVisible", listOf(11u))), screen.script.commands)
        assertEquals(3L, saved.get<Long>("page"))
    }

    /** The object may have moved the chapter since the state that is drawn was made (#943). */
    @Test
    fun `the opening report names the page the object is at, not the one of the state`() {
        val moved = FakeReaderObject(ReaderState.Loaded(between(startPage = 2)))
        moved.onScreen = { it.objectPage = 6u }
        core.reader = moved

        ReaderViewModel(core, screenInputsOf(ReaderRoute(CHAPTER)))

        assertEquals(
            listOf(Command("pageVisible", listOf(6u))),
            moved.screens
                .single()
                .script.commands,
        )
    }

    @Test
    fun `a chapter with no pages reports none`() {
        val text = FakeReaderObject(ReaderState.Loaded(between(ReaderContentType.TEXT, pages = 0, startPage = 0)))
        core.reader = text

        ReaderViewModel(core, screenInputsOf(ReaderRoute(CHAPTER)))

        assertEquals(
            emptyList<Command>(),
            text.screens
                .single()
                .script.commands,
        )
    }

    @Test
    fun `next leaves also when the store could not save`() {
        val viewModel = viewModel()
        screen.script.answer("markFinished") { throw ErrorCode.Transient() }

        viewModel.next()

        assertEquals(NEXT, viewModel.destination)
    }

    @Test
    fun `previous leaves at once, marks nothing and sends what waits`() {
        val viewModel = viewModel()

        viewModel.previous()

        assertEquals(PREVIOUS, viewModel.destination)
        assertEquals(listOf("leave"), commands)
    }

    @Test
    fun `a scroll is told to the object, and none once a neighbour was asked for`() {
        val viewModel = viewModel()

        viewModel.scrolled()
        viewModel.previous()
        viewModel.scrolled()

        assertEquals(listOf("scrolled", "leave"), commands)
    }

    @Test
    fun `the zoom is 100 percent again once a neighbour was opened`() {
        val viewModel = viewModel()
        viewModel.pages.zoom.set(2f)

        viewModel.previous()
        assertEquals(2f, viewModel.pages.zoom.value, 0f)
        viewModel.left()

        assertEquals(1f, viewModel.pages.zoom.value, 0f)
    }

    @Test
    fun `leaving the screen by Back marks nothing`() {
        val viewModel = viewModel()

        assertClosesItsHandles(viewModel, screen.script)

        val opening = Command("pageVisible", listOf(11u))
        assertEquals(listOf(opening, Command("finish", emptyList())), screen.script.commands)
    }

    @Test
    fun `a second tap while the first one leaves does nothing`() {
        val viewModel = viewModel()
        val saving = CompletableDeferred<Unit>()
        screen.finishing = saving

        viewModel.next()
        viewModel.next()
        viewModel.previous()
        // A rotation resumes the screen while the save still runs.
        viewModel.shown()
        viewModel.next()
        saving.complete(Unit)

        assertEquals(listOf("markFinished", "leave"), commands)
        assertEquals(NEXT, viewModel.destination)
        viewModel.left()
        viewModel.next()
        viewModel.previous()
        assertNull(viewModel.destination)
        assertEquals(listOf("markFinished", "leave"), commands)
    }

    @Test
    fun `a screen shown again takes taps and page reports again`() {
        val viewModel = viewModel()
        viewModel.previous()
        viewModel.left()

        viewModel.shown()
        viewModel.pageVisible(3)
        viewModel.previous()

        assertEquals(listOf("leave", "pageVisible", "leave"), commands)
        assertEquals(PREVIOUS, viewModel.destination)
    }

    @Test
    fun `no page is reported while the chapter is left`() {
        val viewModel = viewModel()
        viewModel.pageVisible(4)

        viewModel.next()
        viewModel.pageVisible(5)

        assertEquals(listOf("pageVisible", "markFinished", "leave"), commands)
    }

    @Test
    fun `a neighbour that is none or not downloaded is not opened`() {
        val viewModel = viewModel()
        screen.script.state =
            ReaderState.Loaded(
                between().copy(previous = ReaderNeighbour.None, next = ReaderNeighbour.NotDownloaded(NEXT)),
            )

        viewModel.next()
        viewModel.previous()

        assertNull(viewModel.destination)
        assertEquals(emptyList<String>(), commands)
    }

    /** With no page in the route, a chapter that was just finished would open at the top again. */
    @Test
    fun `a chapter left is rebuilt at the page it was left on`() {
        val saved = SavedStateHandle(mapOf("chapterId" to CHAPTER))
        val untouched = ReaderViewModel(core, saved.screenInputs<ReaderRoute>())

        untouched.next()
        ReaderViewModel(core, saved.screenInputs<ReaderRoute>())

        assertEquals(listOf(null, 11u), reader.opened.map { it.page })
    }

    @Test
    fun `a chapter left after a move is rebuilt at the page moved to, not the opening one`() {
        val saved = SavedStateHandle(mapOf("chapterId" to CHAPTER))
        val moved = ReaderViewModel(core, saved.screenInputs<ReaderRoute>())

        moved.pageVisible(18)
        moved.next()
        ReaderViewModel(core, saved.screenInputs<ReaderRoute>())

        assertEquals(listOf(null, 18u), reader.opened.map { it.page })
    }
}
