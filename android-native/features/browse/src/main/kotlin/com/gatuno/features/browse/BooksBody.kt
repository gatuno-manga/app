package com.gatuno.features.browse

import androidx.annotation.StringRes
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseMore
import com.gatuno.core.ffi.BrowseOfflineNotice
import com.gatuno.core.ffi.BrowseState
import com.gatuno.designsystem.error.throttledMessageRes

/** Whether the action of a view works now, or waits for the answer it asked for. */
internal enum class Waiting { No, Yes }

/** What the page shows under its controls. One at a time: the order of [bodyOf] decides. */
internal sealed interface BooksBody {
    /** The first books load. */
    data object Loading : BooksBody

    /** The books, and [footer] after the last one. */
    data class Listed(
        val footer: BooksFooter,
    ) : BooksBody

    /** The server has no book. */
    data object NoBooks : BooksBody

    /** No book matches the search or the filters. */
    data object NoMatch : BooksBody

    /** Offline: no saved book matches (`BOOK-O4`). */
    data class NoSavedMatch(
        val waiting: Waiting,
    ) : BooksBody

    /** Offline: no book was ever saved (`BOOK-O4`). */
    data class NothingSaved(
        val waiting: Waiting,
    ) : BooksBody

    /** Every book so far is hidden by the sensitive-content setting, and there are more pages. */
    data object OnlyHidden : BooksBody

    /** The first load failed (`BOOK-G2`). */
    data object Failed : BooksBody
}

/** What follows the last book. */
internal enum class BooksFooter {
    Nothing,
    Loading,

    /** The next page failed (`BOOK-C2`). */
    AppendFailed,

    /** The refresh failed: the books are those of the answer before. */
    RefreshFailed,

    /** Paging is paused: the note and its refresh (`BOOK-O3`). */
    Paused,

    /** Paging is paused and the refresh runs. */
    PausedRefreshing,

    /** The last saved book is listed (`BOOK-O4`). */
    EndOfSaved,

    /** The next page is asked for by a tap only. */
    OnRequest,
}

/** The body [state] asks for. `total` has no say: a search can count books that are hidden. */
internal fun bodyOf(state: BrowseState): BooksBody =
    if (state.books.isNotEmpty()) BooksBody.Listed(footerOf(state)) else bodyWithoutBooks(state)

private fun bodyWithoutBooks(state: BrowseState): BooksBody {
    val load = state.load
    val waiting = if (load is BrowseLoad.Loading || load is BrowseLoad.Refreshing) Waiting.Yes else Waiting.No
    return when {
        // The offline views stay while their own Retry runs.
        state.offlineNotice == BrowseOfflineNotice.NOTHING_SAVED -> BooksBody.NothingSaved(waiting)
        load is BrowseLoad.Failed -> BooksBody.Failed
        load is BrowseLoad.Ready && load.more != BrowseMore.EXHAUSTED -> BooksBody.OnlyHidden
        state.offlineNotice == BrowseOfflineNotice.NO_MATCH -> BooksBody.NoSavedMatch(waiting)
        load is BrowseLoad.Ready -> bodyAtTheEnd(state)
        else -> BooksBody.Loading
    }
}

private fun bodyAtTheEnd(state: BrowseState): BooksBody {
    val narrowed = state.query.search.isNotBlank() || state.activeFilters.isNotEmpty()
    return if (narrowed) BooksBody.NoMatch else BooksBody.NoBooks
}

/**
 * While paging is paused its note wins over a failure: a retry would ask a server that does not
 * answer, and the refresh of the note leads to the saved books.
 */
private fun footerOf(state: BrowseState): BooksFooter {
    val load = state.load
    val paused = state.offlineNotice == BrowseOfflineNotice.PAGING_PAUSED
    return when {
        load is BrowseLoad.LoadingMore -> BooksFooter.Loading
        paused && load is BrowseLoad.Refreshing -> BooksFooter.PausedRefreshing
        paused -> BooksFooter.Paused
        load is BrowseLoad.AppendFailed -> BooksFooter.AppendFailed
        load is BrowseLoad.Failed -> BooksFooter.RefreshFailed
        load is BrowseLoad.Ready && load.more == BrowseMore.ON_REQUEST -> BooksFooter.OnRequest
        state.offlineNotice == BrowseOfflineNotice.END_OF_SAVED_BOOKS -> BooksFooter.EndOfSaved
        else -> BooksFooter.Nothing
    }
}

/** The sentence of a failure that has one of its own: "too many requests" says why. */
@StringRes
internal fun BrowseState.failureReason(): Int? {
    val failure =
        when (val load = load) {
            is BrowseLoad.Failed -> load.failure
            is BrowseLoad.AppendFailed -> load.failure
            else -> null
        }
    return throttledMessageRes((failure as? BrowseFailure.Failed)?.code)
}

/** Whether the end of the list asks for the next page: not after a failure, nor while paused. */
internal fun pagesOnScroll(state: BrowseState): Boolean {
    val load = state.load
    val available = load is BrowseLoad.Ready && load.more == BrowseMore.AVAILABLE
    return available && state.offlineNotice != BrowseOfflineNotice.PAGING_PAUSED
}

/** Whether the books listed are the saved ones, which the note over them says (`BOOK-O1`). */
internal fun listsSavedBooks(state: BrowseState): Boolean =
    state.books.isNotEmpty() &&
        (
            state.offlineNotice == BrowseOfflineNotice.SAVED_BOOKS ||
                state.offlineNotice == BrowseOfflineNotice.END_OF_SAVED_BOOKS
        )
