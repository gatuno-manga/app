package com.gatuno.features.home

import com.gatuno.core.ffi.BrowseSort
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.HomeBook
import com.gatuno.core.ffi.HomeBookType
import com.gatuno.core.ffi.HomeRetry
import com.gatuno.core.ffi.HomeSection
import com.gatuno.core.ffi.HomeSort
import com.gatuno.core.ffi.HomeSortDirection
import com.gatuno.core.ffi.HomeSortField
import com.gatuno.core.ffi.HomeState
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.LaunchIntent
import com.gatuno.designsystem.book.CoverSpot
import com.gatuno.designsystem.book.PressedBook
import com.gatuno.designsystem.components.atoms.ButtonState
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.components.molecules.book.BookSummary

/** The cover the image atom asks for, or null when the book has none. */
internal fun HomeBook.coverImage(): ImageResource? = cover?.let { ImageResource.Cover(bookId, it) }

/** What the card of this book draws in [section], the name of its row. */
internal fun HomeBook.summary(section: String): BookSummary =
    BookSummary(
        title = title,
        kind = bookType?.kind(),
        cover = coverImage(),
        spot = CoverSpot(bookId, section),
        reading = reading,
    )

/** The book of a card in [section], as its quick actions need it. */
internal fun HomeBook.pressed(section: String): PressedBook = PressedBook(bookId, summary(section))

private fun HomeBookType.kind(): BookKind =
    when (this) {
        HomeBookType.MANGA -> BookKind.Manga
        HomeBookType.MANHWA -> BookKind.Manhwa
        HomeBookType.MANHUA -> BookKind.Manhua
        HomeBookType.BOOK -> BookKind.Book
        HomeBookType.OTHER -> BookKind.Other
    }

/** The look of the Retry of a section, which is busy while what failed is loaded again. */
internal fun HomeSection.retryState(): ButtonState =
    when (retry) {
        HomeRetry.IDLE -> ButtonState.Enabled
        HomeRetry.RUNNING -> ButtonState.Loading
    }

/** The look of the Retry of the page, whose load is the one of the two lists (`HOME-O2`). */
internal fun HomeState.pageRetry(): ButtonState =
    if (latestUpdates.retry == HomeRetry.RUNNING) latestUpdates.retryState() else recentlyAdded.retryState()

/** The books list in the order of a section, for its "View all" (`HOME-C6`, `HOME-C7`). */
internal fun HomeSort.booksList(): Destination = Destination.Browse(LaunchIntent(focus = null, sort = browseSort()))

private fun HomeSort.browseSort(): BrowseSort {
    val newest = direction == HomeSortDirection.DESCENDING
    return when (field) {
        HomeSortField.UPDATED_AT -> if (newest) BrowseSort.UPDATED_NEWEST else BrowseSort.UPDATED_OLDEST
        HomeSortField.CREATED_AT -> if (newest) BrowseSort.ADDED_NEWEST else BrowseSort.ADDED_OLDEST
    }
}
