package com.gatuno.features.bookdetails

import androidx.annotation.StringRes
import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Destination

/** The primary button (`BOOK-C13`). */
@Immutable
internal sealed interface ReadAction {
    /** No button: there is nothing to open, or every chapter was read. */
    data object None : ReadAction

    /** The first chapters, which say what it opens, are on their way, so its room is kept. */
    data object Pending : ReadAction

    data class Read(
        @param:StringRes val label: Int,
        val destination: Destination,
    ) : ReadAction
}

/** The button of [details]; null is a book that loads. */
internal fun readActionOf(details: BookDetailsContent?): ReadAction =
    when (val primary = details?.primary) {
        null -> ReadAction.Pending
        is BookDetailsPrimary.Start ->
            ReadAction.Read(R.string.book_details_books_start_reading, Destination.Reader(primary.chapterId, 0u))
        is BookDetailsPrimary.Continue ->
            ReadAction.Read(
                R.string.book_details_books_continue_reading,
                Destination.Reader(primary.chapterId, primary.page),
            )
        BookDetailsPrimary.Finished -> ReadAction.None
        BookDetailsPrimary.Unavailable ->
            if (details.paging == BookDetailsPaging.Loading) ReadAction.Pending else ReadAction.None
    }

/**
 * The state of the book details object, and the button that goes with it. What the downloads change is in
 * [downloads] and not in [state], which stays the same object meanwhile.
 */
@Immutable
data class ShownDetails internal constructor(
    val state: BookDetailsState,
    internal val read: ReadAction,
    internal val downloads: BookDownloads,
)

/**
 * What is shown when the object tells [next]. While the chapters of a book that is on screen load again,
 * after a change of order or a Retry, the core does not know the button: the last one stays, so that
 * nothing under it moves.
 */
internal fun ShownDetails?.then(next: BookDetailsState): ShownDetails {
    val told = readActionOf((next as? BookDetailsState.Loaded)?.content)
    val kept = this?.read?.takeIf { told == ReadAction.Pending && next is BookDetailsState.Loaded }
    return ShownDetails(next.withoutDownloads(this?.state), kept ?: told, next.downloads())
}
