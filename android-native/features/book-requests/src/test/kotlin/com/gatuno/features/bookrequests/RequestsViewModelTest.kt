package com.gatuno.features.bookrequests

import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.LoadingBookRequests
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.shadows.ShadowLooper

/** Each ViewModel bridges its object and closes it (`REQ-G5`). */
@RunWith(RobolectricTestRunner::class)
class RequestsViewModelTest {
    private val fixture = RequestsFixture(LoadingBookRequests)

    @Test
    fun `the list follows its object, sends its commands and closes it`() {
        val viewModel = RequestsListViewModel(fixture.core, screenInputsOf(RequestsListRoute))
        assertEquals(LoadingBookRequests, viewModel.state.value)

        fixture.list.script.state = manyRequests(2)
        ShadowLooper.idleMainLooper()
        assertEquals(manyRequests(2), viewModel.state.value)

        viewModel.loadMore()
        viewModel.refresh()
        viewModel.retry()
        assertEquals(listOf("loadMore", "refresh", "retry"), fixture.list.script.names)
        assertClosesItsHandles(viewModel, fixture.list.script)
    }

    @Test
    fun `the form follows its object, sends its commands and closes it`() {
        val viewModel = RequestFormViewModel(fixture.core, screenInputsOf(RequestFormRoute))
        fixture.form.script.state = ReadyForm
        ShadowLooper.idleMainLooper()
        assertEquals(BookRequestFormStage.READY, viewModel.state.value.stage)

        viewModel.type(BookRequestField.URL, ADDRESS)
        viewModel.submit()
        assertEquals(ADDRESS, fixture.form.typed(BookRequestField.URL))
        assertEquals(listOf("setField", "submit"), fixture.form.script.names)
        assertClosesItsHandles(viewModel, fixture.form.script)
    }

    @Test
    fun `a command the core refuses does not end the process`() {
        val viewModel = RequestFormViewModel(fixture.core, screenInputsOf(RequestFormRoute))
        fixture.form.script.answer("submit") { throw ErrorCode.ChangingServer() }

        viewModel.submit()
        ShadowLooper.idleMainLooper()
        assertEquals(listOf("submit"), fixture.form.script.names)
        assertClosesItsHandles(viewModel, fixture.form.script)
    }
}
