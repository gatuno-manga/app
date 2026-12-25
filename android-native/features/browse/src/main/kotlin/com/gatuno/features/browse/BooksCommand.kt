package com.gatuno.features.browse

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseFilterEdit
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseScreen
import com.gatuno.core.ffi.Destination
import com.gatuno.designsystem.book.PressedBook

/** One thing the page asks of the books list object. [run] is the call it stands for. */
internal sealed class BooksCommand(
    val run: BrowseScreen.() -> Unit,
) {
    /** The search text changed. */
    class Search(
        val text: String,
    ) : BooksCommand({ search(text) })

    /** A choice of the sort sheet. */
    class SortBy(
        val sort: BrowseListSort,
    ) : BooksCommand({ sort(sort) })

    /** The next page. */
    data object More : BooksCommand({ loadMore() })

    /** Page 1 again; offline it is also the way to the saved books. */
    data object Refresh : BooksCommand({ refresh() })

    /** The page that failed, again. */
    data object Retry : BooksCommand({ retry() })

    /** A layout of the view options. */
    class Mode(
        val mode: BrowseLayoutMode,
    ) : BooksCommand({ setLayout(mode) })

    /** A column count of the view options. */
    class Columns(
        val columns: Int,
    ) : BooksCommand({ setColumns(columns.toUInt()) })

    /** The search field took the focus a launch intent asked for. */
    class FocusTaken(
        val nonce: ULong,
    ) : BooksCommand({ focusTaken(nonce) })

    data object OpenFilters : BooksCommand({ openFilters() })

    /** A change of the filter draft. */
    class EditFilter(
        val edit: BrowseFilterEdit,
    ) : BooksCommand({ editFilter(edit) })

    data object ClearFilters : BooksCommand({ clearFilters() })

    data object CancelFilters : BooksCommand({ cancelFilters() })

    data object ApplyFilters : BooksCommand({ applyFilters() })

    /** The remove action of a chip. */
    class RemoveFilter(
        val active: BrowseActiveFilter,
    ) : BooksCommand({ removeFilter(active) })

    /** The tags or the authors that failed, again. */
    data object RetryOptions : BooksCommand({ retryFilterOptions() })
}

/**
 * What a tap does: opens a destination (the app crate decides what shows) or sends a command. A long
 * press on a book opens its quick actions.
 */
@Immutable
internal class BooksActions(
    val open: (Destination) -> Unit,
    val send: (BooksCommand) -> Unit,
    val showActions: (PressedBook) -> Unit,
)
