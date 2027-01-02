package com.gatuno.features.reader

import androidx.lifecycle.SavedStateHandle
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.ReaderState
import com.gatuno.core.ffi.ReaderTheme
import com.gatuno.core.ffi.ReaderValuesListener
import com.gatuno.core.ids.ChapterId
import com.gatuno.featureapi.route.ReaderRoute
import com.gatuno.featureapi.screen.screenInputs
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.featureapi.unfinished.Unfinished
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeReaderObject
import com.gatuno.testing.fakes.FakeReaderPreferences
import com.gatuno.testing.fakes.FakeScreenObject.Command
import com.gatuno.testing.fakes.OpenedReader
import com.gatuno.testing.fakes.readerValues
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

@RunWith(RobolectricTestRunner::class)
class ReaderViewModelTest {
    private val reader = FakeReaderObject(ReaderState.Loading)
    private val preferences = FakeReaderPreferences()
    private val core =
        FakeCore().apply {
            reader = this@ReaderViewModelTest.reader
            preferences = this@ReaderViewModelTest.preferences
        }

    private fun viewModel(route: ReaderRoute = ReaderRoute(CHAPTER, 4)) = ReaderViewModel(core, screenInputsOf(route))

    @Test
    fun `one object is opened from the chapter id and the page of the route`() {
        viewModel(ReaderRoute(CHAPTER, 4))

        assertEquals(listOf(OpenedReader(ChapterId(CHAPTER), 4u)), reader.opened)
    }

    @Test
    fun `a route with no page gives the object none, so it opens where the chapter was left`() {
        viewModel(ReaderRoute(CHAPTER))

        assertNull(reader.opened.single().page)
    }

    @Test
    fun `the state is the one of the object and follows it`() {
        val viewModel = viewModel()
        assertEquals(ReaderState.Loading, viewModel.state.value)

        reader.screens
            .single()
            .script.state = ReaderState.Offline(stillOffline = 2u)

        assertEquals(ReaderState.Offline(stillOffline = 2u), viewModel.state.value)
    }

    @Test
    fun `retry is the retry command of the object`() {
        viewModel().retry()

        assertEquals(
            listOf(Command("retry", emptyList())),
            reader.screens
                .single()
                .script.commands,
        )
    }

    @Test
    fun `a retry the core refuses does not throw`() {
        val viewModel = viewModel()
        reader.screens
            .single()
            .script
            .answer("retry") { throw ErrorCode.ChangingServer() }

        viewModel.retry()

        assertEquals(
            listOf(Command("retry", emptyList())),
            reader.screens
                .single()
                .script.commands,
        )
    }

    @Test
    fun `clearing the ViewModel finishes and closes the object once`() {
        val viewModel = viewModel()
        val script = reader.screens.single().script

        assertClosesItsHandles(viewModel, script)

        assertEquals(listOf(Command("finish", emptyList())), script.commands)
        assertEquals(1, script.closeCount)
    }

    /** What a restart of the app waits for (#924): the place of the open chapter is stored. */
    @Test
    fun `the object saves its reports for a restart until the screen is left`() =
        runTest {
            Unfinished.forget()
            val viewModel = viewModel()
            val script = reader.screens.single().script

            Unfinished.settle()
            assertEquals(listOf(Command("flush", emptyList())), script.commands)

            assertClosesItsHandles(viewModel, script)
            Unfinished.settle()
            assertEquals(1, script.commands.count { it.name == "flush" })
        }

    /** A restart of the app (#924) waits for running work, and this wait can last for ever. */
    @Test
    fun `a wait for the server that is away holds no restart back`() {
        Unfinished.forget()
        val viewModel = viewModel()
        var asked = false
        reader.screens.single().askPageAgain = {
            asked = true
            awaitCancellation()
        }

        val waiting = CoroutineScope(Dispatchers.Main).launch { viewModel.pages.source(5).mayAskAgain() }
        ShadowLooper.idleMainLooper()

        assertTrue(asked)
        assertTrue(Unfinished.idle)
        waiting.cancel()
    }

    @Test
    fun `an object whose finish the core refuses is closed all the same`() {
        val viewModel = viewModel()
        val script = reader.screens.single().script
        script.answer("finish") { throw ErrorCode.ChangingServer() }

        assertClosesItsHandles(viewModel, script)

        assertTrue(script.closed)
    }

    @Test
    fun `the page the user is on is saved and a rebuilt ViewModel opens there`() {
        val saved = SavedStateHandle(mapOf("chapterId" to CHAPTER, "page" to 4L))
        ReaderViewModel(core, saved.screenInputs<ReaderRoute>()).pageVisible(9)

        // Process death keeps the saved values and nothing of the first ViewModel.
        val restored =
            SavedStateHandle(
                mapOf(
                    "chapterId" to saved.get<String>("chapterId"),
                    "page" to saved.get<Long>("page"),
                ),
            )
        ReaderViewModel(core, restored.screenInputs<ReaderRoute>())

        assertEquals(listOf(4u, 9u), reader.opened.map { it.page })
        assertEquals(2, reader.screens.size)
    }

    @Test
    fun `the reader theme is the preference value and follows it`() {
        val viewModel = viewModel()
        assertEquals(ReaderTheme.STANDARD, viewModel.values.value?.theme)

        preferences.script.state = readerValues(ReaderTheme.SEPIA)

        assertEquals(ReaderTheme.SEPIA, viewModel.values.value?.theme)
        assertEquals(1, reader.screens.size)
    }

    @Test
    fun `a refused theme stream leaves the values unknown`() {
        core.preferences =
            object : FakeReaderPreferences() {
                override fun subscribeReaderValues(listener: ReaderValuesListener) = throw ErrorCode.ChangingServer()
            }

        assertNull(viewModel().values.value)
    }
}
