package com.gatuno.features.bookrequests

import com.gatuno.core.ffi.BookRequestListListener
import com.gatuno.core.ffi.BookRequestListScreen
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.Core
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.RequestsListRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/**
 * The ViewModel of the requests list. The object of #457 owns the pages, what is saved and the
 * reloads; this only bridges it and closes it with the back-stack entry (`REQ-G5`).
 */
class RequestsListViewModel(
    core: Core,
    inputs: ScreenInputs<RequestsListRoute>,
) : ScreenViewModel<RequestsListRoute>(core, inputs) {
    private val screen =
        handle(create = { core.bookRequests().openList() }, current = { it.state() }, updates = { it.states() })

    val state: StateFlow<BookRequestListState> = screen.state

    fun loadMore() = screen.command { it.loadMore() }

    fun refresh() = screen.command { it.refresh() }

    fun retry() = screen.command { it.retry() }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun BookRequestListScreen.states(): Flow<BookRequestListState> =
    watchFlow { sink -> subscribeState(ListRelay(sink)) }

private class ListRelay(
    private val sink: WatchSink<BookRequestListState>,
) : BookRequestListListener {
    override fun value(state: BookRequestListState) = sink.value(state)

    override fun closed() = sink.closed()
}
