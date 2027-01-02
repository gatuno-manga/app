package com.gatuno.features.bookrequests

import com.gatuno.core.ffi.BookRequestFailure
import com.gatuno.core.ffi.BookRequestListState
import com.gatuno.core.ffi.BookRequestLoad
import com.gatuno.core.ffi.BookRequestMore

/** What the list page shows under its bar. */
internal sealed interface RequestsBody {
    /** The first page loads. */
    data object Loading : RequestsBody

    /** The requests, with what failed or loads at one of their ends. */
    data object Listed : RequestsBody

    /** The user asked for no book yet. */
    data object Empty : RequestsBody

    /** Offline, and nothing is saved (`REQ-O1`). */
    data object NothingSaved : RequestsBody

    /** The first page failed. */
    data class Failed(
        val failure: BookRequestFailure,
    ) : RequestsBody
}

internal fun bodyOf(state: BookRequestListState): RequestsBody {
    val load = state.load
    return when {
        state.requests.isNotEmpty() -> RequestsBody.Listed
        load is BookRequestLoad.Ready -> RequestsBody.Empty
        load is BookRequestLoad.Failed -> failed(load.failure)
        load is BookRequestLoad.MoreFailed -> failed(load.failure)
        else -> RequestsBody.Loading
    }
}

private fun failed(failure: BookRequestFailure): RequestsBody =
    if (failure == BookRequestFailure.Offline) RequestsBody.NothingSaved else RequestsBody.Failed(failure)

/** Whether the end of the list asks for the next page: not after a failure, which has its own Retry. */
internal fun pagesOnScroll(load: BookRequestLoad): Boolean =
    load is BookRequestLoad.Ready && load.more == BookRequestMore.AVAILABLE
