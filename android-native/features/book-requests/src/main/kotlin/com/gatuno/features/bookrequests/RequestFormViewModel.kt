package com.gatuno.features.bookrequests

import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFormListener
import com.gatuno.core.ffi.BookRequestFormScreen
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.core.ffi.Core
import com.gatuno.core.stream.WatchSink
import com.gatuno.core.stream.watchFlow
import com.gatuno.featureapi.route.RequestFormRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.StateFlow

/**
 * The ViewModel of the request form. The object of #457 owns the rules of the fields and the submit;
 * this only bridges it and closes it with the back-stack entry (`REQ-G5`).
 */
class RequestFormViewModel(
    core: Core,
    inputs: ScreenInputs<RequestFormRoute>,
) : ScreenViewModel<RequestFormRoute>(core, inputs) {
    private val screen =
        handle(create = { core.bookRequests().openForm() }, current = { it.state() }, updates = { it.states() })

    val state: StateFlow<BookRequestFormState> = screen.state

    fun type(
        field: BookRequestField,
        text: String,
    ) = screen.command { it.setField(field, text) }

    fun submit() = screen.command { it.submit() }
}

/** The state of the object, as a flow. See [watchFlow] for what it guarantees. */
private fun BookRequestFormScreen.states(): Flow<BookRequestFormState> =
    watchFlow { sink -> subscribeState(FormRelay(sink)) }

private class FormRelay(
    private val sink: WatchSink<BookRequestFormState>,
) : BookRequestFormListener {
    override fun value(state: BookRequestFormState) = sink.value(state)

    override fun closed() = sink.closed()
}
