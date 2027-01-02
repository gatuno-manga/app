package com.gatuno.testing.fakes

import com.gatuno.core.ffi.BookRequestField
import com.gatuno.core.ffi.BookRequestFieldState
import com.gatuno.core.ffi.BookRequestFormListener
import com.gatuno.core.ffi.BookRequestFormScreen
import com.gatuno.core.ffi.BookRequestFormStage
import com.gatuno.core.ffi.BookRequestFormState
import com.gatuno.core.ffi.BookRequestListListener
import com.gatuno.core.ffi.BookRequestListScreen
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.core.ffi.NoHandle
import com.gatuno.core.ffi.Subscription

/** A requests list that loads its first page. */
val LoadingBookRequests = BookRequestListState(emptyList(), null, BookRequestLoad.Loading)

/** A request form with nothing typed. */
val EmptyBookRequestForm =
    BookRequestFormState(
        title = "",
        url = "",
        reason = "",
        titleState = BookRequestFieldState.EMPTY,
        urlState = BookRequestFieldState.EMPTY,
        reasonState = BookRequestFieldState.EMPTY,
        stage = BookRequestFormStage.NOT_READY,
        error = null,
    )

/** A [BookRequestListScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads (#458). */
open class FakeBookRequestListScreen(
    first: BookRequestListState = LoadingBookRequests,
) : BookRequestListScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): BookRequestListState = script.state

    override fun subscribeState(listener: BookRequestListListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun loadMore() = script.command<Unit>("loadMore")

    override fun refresh() = script.command<Unit>("refresh")

    override fun retry() = script.command<Unit>("retry")

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/**
 * A [BookRequestFormScreen] with no Rust object behind it, over a [FakeScreenObject] a test reads
 * (#458). It notes what is typed and judges nothing: a test sets the state the core would answer.
 */
open class FakeBookRequestFormScreen(
    first: BookRequestFormState = EmptyBookRequestForm,
) : BookRequestFormScreen(NoHandle) {
    val script = FakeScreenObject(first)

    override fun state(): BookRequestFormState = script.state

    override fun subscribeState(listener: BookRequestFormListener): Subscription =
        script.subscribe(listener::value, listener::closed)

    override fun setField(
        field: BookRequestField,
        text: String,
    ) = script.command<Unit>("setField", field, text)

    override fun submit() = script.command<Unit>("submit")

    override fun finish() = script.command<Unit>("finish")

    override fun close() = script.close()
}

/** A [com.gatuno.core.ffi.BookRequests] that answers a new fake screen object for each call, and keeps them. */
open class FakeBookRequestsObject(
    var firstList: BookRequestListState = LoadingBookRequests,
    var firstForm: BookRequestFormState = EmptyBookRequestForm,
) : FakeBookRequests() {
    val lists = mutableListOf<FakeBookRequestListScreen>()
    val forms = mutableListOf<FakeBookRequestFormScreen>()

    override fun openList(): BookRequestListScreen = FakeBookRequestListScreen(firstList).also(lists::add)

    override fun openForm(): BookRequestFormScreen = FakeBookRequestFormScreen(firstForm).also(forms::add)
}
