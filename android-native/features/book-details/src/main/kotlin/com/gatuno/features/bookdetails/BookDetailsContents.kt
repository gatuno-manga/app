package com.gatuno.features.bookdetails

import androidx.annotation.StringRes
import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.BookDetailsBook
import com.gatuno.core.ffi.BookDetailsBookType
import com.gatuno.core.ffi.BookDetailsChapter
import com.gatuno.core.ffi.BookDetailsContent
import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsSource
import com.gatuno.core.ffi.BookDetailsState
import com.gatuno.core.ffi.Connection
import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ids.BookId
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.error.throttledMessageRes

/** What the page of a book draws. */
@Immutable
internal sealed interface PageContent {
    val bookId: BookId

    /** The book: [details] is null while it loads. */
    data class Book(
        override val bookId: BookId,
        val details: BookDetailsContent?,
        val read: ReadAction,
        val note: SavedNote,
    ) : PageContent

    /** There is no book to show. */
    data class Missing(
        override val bookId: BookId,
        val failure: BookDetailsFailure,
    ) : PageContent
}

internal fun pageOf(
    bookId: BookId,
    shown: ShownDetails,
    connection: Connection?,
): PageContent {
    val state = shown.state
    return when {
        state is BookDetailsState.Loaded ->
            PageContent.Book(bookId, state.content, shown.read, savedNote(state.content, connection))
        // It is opened again at once.
        state is BookDetailsState.Failed && !state.endedWithItsSession() ->
            PageContent.Missing(bookId, state.failure)
        else -> PageContent.Book(bookId, details = null, shown.read, SavedNote.None)
    }
}

/** What the page says under it of saved data. */
internal enum class SavedNote {
    None,

    /** "Offline": the server did not give it. */
    Offline,

    /** The server is there and refused for "too many requests" (#973). */
    Limited,
}

/**
 * Saved data is always said to be saved (`BOOK-G1`). While the app is offline the shell has the banner,
 * so the page draws one only when the server is there and what it shows is still the saved copy.
 */
private fun savedNote(
    content: BookDetailsContent,
    connection: Connection?,
): SavedNote {
    val sources = setOf(content.bookSource, content.chaptersSource)
    return when {
        connection != Connection.ONLINE -> SavedNote.None
        BookDetailsSource.CACHE in sources -> SavedNote.Offline
        BookDetailsSource.LIMITED in sources -> SavedNote.Limited
        else -> SavedNote.None
    }
}

/** The texts of the header and what follows it. A field the book does not have is null or empty. */
@Immutable
internal data class BookTexts(
    val title: String,
    val authors: String?,
    val kind: BookKind?,
    val chapters: Int?,
    val year: Int?,
    val sensitive: List<String>,
    val tags: List<String>,
    val synopsis: String?,
    val originalLanguage: String?,
)

internal fun BookDetailsBook.texts(): BookTexts =
    BookTexts(
        title = title,
        authors = authors.joinToString { it.name }.ifBlank { null },
        kind = bookType?.kind(),
        chapters = chapterCount?.toInt(),
        year = publicationYear?.toInt(),
        // Not known looks like none: the page never says that a book has none.
        sensitive = sensitiveContent.orEmpty(),
        tags = tags.map { it.name },
        synopsis = description?.trim()?.ifEmpty { null },
        originalLanguage = originalLanguage,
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

/**
 * What a tap on a ready chapter opens. With no page the reader opens at the saved one, and a finished
 * chapter at the top, by the number of pages it has now (`BOOK-C15`, `READ-R1`).
 */
internal fun BookDetailsChapter.reader(): Destination = Destination.Reader(chapterId, null)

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
            is BookDetailsFailure.Shared -> throttledMessageRes(code) ?: R.string.book_details_load_failed
        }
