package com.gatuno.features.bookdetails

import androidx.annotation.StringRes
import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BookDetailsBook
import com.gatuno.core.ffi.BookDetailsBookType
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsSource
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.molecules.BannerVisibility
import com.gatuno.designsystem.components.molecules.book.BookKind

/** What the page of a book draws. */
@Immutable
internal sealed interface PageContent {
    val bookId: BookId

    /** The book: [details] is null while it loads. */
    data class Book(
        override val bookId: BookId,
        val details: BookDetailsContent?,
        val offline: BannerVisibility,
    ) : PageContent

    /** There is no book to show. */
    data class Missing(
        override val bookId: BookId,
        val failure: BookDetailsFailure,
    ) : PageContent
}

internal fun pageOf(
    bookId: BookId,
    state: BookDetailsState,
    connection: Connection?,
): PageContent =
    when {
        state is BookDetailsState.Loaded ->
            PageContent.Book(bookId, state.content, offlineBanner(state.content, connection))
        // It is opened again at once.
        state is BookDetailsState.Failed && !state.endedWithItsSession() ->
            PageContent.Missing(bookId, state.failure)
        else -> PageContent.Book(bookId, details = null, BannerVisibility.Hidden)
    }

/**
 * Saved data is always said to be saved (`BOOK-G1`). While the app is offline the shell has the banner,
 * so the page draws it only when the server is there again and what it shows is still the saved copy.
 */
private fun offlineBanner(
    content: BookDetailsContent,
    connection: Connection?,
): BannerVisibility {
    val saved = content.bookSource == BookDetailsSource.CACHE || content.chaptersSource == BookDetailsSource.CACHE
    return if (saved && connection == Connection.ONLINE) BannerVisibility.Visible else BannerVisibility.Hidden
}

/** The texts of the header and what follows it. A field the book does not have is null or empty. */
@Immutable
internal data class BookTexts(
    val title: String,
    val authors: String?,
    val kind: BookKind?,
    val chapters: Int?,
    val year: Int?,
    val tags: List<String>,
    val synopsis: String?,
)

internal fun BookDetailsBook.texts(): BookTexts =
    BookTexts(
        title = title,
        authors = authors.joinToString { it.name }.ifBlank { null },
        kind = bookType?.kind(),
        chapters = chapterCount?.toInt(),
        year = publicationYear?.toInt(),
        tags = tags.map { it.name },
        synopsis = description?.trim()?.ifEmpty { null },
    )

internal fun BookDetailsBook.coverImage(): ImageResource? = cover?.let { ImageResource.Cover(bookId, it) }

private fun BookDetailsBookType.kind(): BookKind =
    when (this) {
        BookDetailsBookType.MANGA -> BookKind.Manga
        BookDetailsBookType.MANHWA -> BookKind.Manhwa
        BookDetailsBookType.MANHUA -> BookKind.Manhua
        BookDetailsBookType.BOOK -> BookKind.Book
        BookDetailsBookType.OTHER -> BookKind.Other
    }

/** The primary button (`BOOK-C13`). */
@Immutable
internal sealed interface ReadAction {
    /** No button: there is nothing to open, or every chapter was read. */
    data object None : ReadAction

    /** The chapters that say what it opens are on their way, so its room is kept. */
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

/** What a tap on a ready chapter opens: its saved page (`BOOK-C15`). */
internal fun BookDetailsChapter.reader(): Destination = Destination.Reader(chapterId, openAt)

/** What the list of chapters shows. */
internal sealed interface ChaptersBody {
    /** The first page loads: at first, and after a change of order. */
    data object Loading : ChaptersBody

    /** The chapters, and [footer] after the last one. */
    data class Listed(
        val footer: ChaptersFooter,
    ) : ChaptersBody

    /** The server has no chapter of the book. */
    data object NoChapters : ChaptersBody

    /** This device has no chapter of the book; the server can have some. */
    data object NoneSaved : ChaptersBody

    /** The first page failed. */
    data object Failed : ChaptersBody
}

/** What follows the last chapter. */
internal enum class ChaptersFooter {
    Nothing,
    Loading,

    /** The next page failed. */
    Failed,

    /** The last saved chapter is listed; the server can have more (`BOOK-O7`). */
    EndOfSaved,
}

internal fun chaptersBodyOf(details: BookDetailsContent?): ChaptersBody =
    when {
        details == null -> ChaptersBody.Loading
        details.chapters.isNotEmpty() -> ChaptersBody.Listed(footerOf(details.paging))
        else -> bodyWithoutChapters(details.paging)
    }

private fun footerOf(paging: BookDetailsPaging): ChaptersFooter =
    when (paging) {
        BookDetailsPaging.Loading, BookDetailsPaging.LoadingMore -> ChaptersFooter.Loading
        BookDetailsPaging.More, BookDetailsPaging.End -> ChaptersFooter.Nothing
        BookDetailsPaging.Cached -> ChaptersFooter.EndOfSaved
        is BookDetailsPaging.Failed -> ChaptersFooter.Failed
    }

private fun bodyWithoutChapters(paging: BookDetailsPaging): ChaptersBody =
    when (paging) {
        BookDetailsPaging.Loading, BookDetailsPaging.LoadingMore, BookDetailsPaging.More -> ChaptersBody.Loading
        BookDetailsPaging.End -> ChaptersBody.NoChapters
        BookDetailsPaging.Cached -> ChaptersBody.NoneSaved
        is BookDetailsPaging.Failed -> ChaptersBody.Failed
    }

/** Why there is no book. A shared code says no more than that it could not be loaded. */
@get:StringRes
internal val BookDetailsFailure.message: Int
    get() =
        when (this) {
            BookDetailsFailure.Offline -> R.string.book_details_not_saved
            BookDetailsFailure.NotFound -> R.string.book_details_not_found
            is BookDetailsFailure.Shared -> R.string.book_details_load_failed
        }
