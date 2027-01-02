package com.gatuno.features.browse

import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseBook
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.core.ffi.BrowseSensitiveClass
import com.gatuno.core.ffi.BrowseYearOperator
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.book.CoverSpot
import com.gatuno.designsystem.book.PressedBook
import com.gatuno.designsystem.components.molecules.book.BookKind
import com.gatuno.designsystem.components.molecules.book.BookSummary
import com.gatuno.features.browse.components.atoms.ChipTone
import com.gatuno.designsystem.R as DesignR

/** What the card, the cover or the row of this book draws. */
internal fun BrowseBook.summary(): BookSummary =
    BookSummary(
        title = title,
        kind = bookType?.kind(),
        cover = cover?.let { ImageResource.Cover(bookId, it) },
        description = description,
        spot = CoverSpot(bookId, "books"),
        reading = reading,
    )

/** The book as its quick actions need it. */
internal fun BrowseBook.pressed(): PressedBook = PressedBook(bookId, summary())

private fun BrowseBookType.kind(): BookKind =
    when (this) {
        BrowseBookType.MANGA -> BookKind.Manga
        BrowseBookType.MANHWA -> BookKind.Manhwa
        BrowseBookType.MANHUA -> BookKind.Manhua
        BrowseBookType.BOOK -> BookKind.Book
        BrowseBookType.OTHER -> BookKind.Other
    }

/** The name of a book type, the one its badge shows. */
@get:StringRes
internal val BrowseBookType.text: Int
    get() =
        when (this) {
            BrowseBookType.MANGA -> DesignR.string.book_type_manga
            BrowseBookType.MANHWA -> DesignR.string.book_type_manhwa
            BrowseBookType.MANHUA -> DesignR.string.book_type_manhua
            BrowseBookType.BOOK -> DesignR.string.book_type_book
            BrowseBookType.OTHER -> DesignR.string.book_type_other
        }

@get:StringRes
internal val BrowseListSort.text: Int
    get() =
        when (this) {
            BrowseListSort.ADDED_NEWEST -> R.string.browse_books_sort_most_recent_added
            BrowseListSort.ADDED_OLDEST -> R.string.browse_books_sort_oldest_added
            BrowseListSort.TITLE_ASCENDING -> R.string.browse_books_sort_alphabetical_a_z
            BrowseListSort.TITLE_DESCENDING -> R.string.browse_books_sort_alphabetical_z_a
            BrowseListSort.UPDATED_NEWEST -> R.string.browse_books_sort_most_recent_update
            BrowseListSort.UPDATED_OLDEST -> R.string.browse_books_sort_oldest_update
            BrowseListSort.PUBLISHED_NEWEST -> R.string.browse_books_sort_most_recent_published
            BrowseListSort.PUBLISHED_OLDEST -> R.string.browse_books_sort_oldest_published
        }

@get:StringRes
internal val BrowseSensitiveClass.text: Int
    get() =
        when (this) {
            BrowseSensitiveClass.SAFE -> R.string.browse_books_sensitive_safe
            BrowseSensitiveClass.ECCHI -> R.string.browse_books_sensitive_ecchi
            BrowseSensitiveClass.GORE -> R.string.browse_books_sensitive_gore
        }

@get:StringRes
internal val BrowseYearOperator.text: Int
    get() =
        when (this) {
            BrowseYearOperator.BEFORE -> R.string.browse_books_operator_before
            BrowseYearOperator.BEFORE_OR_EQUAL -> R.string.browse_books_operator_before_equal
            BrowseYearOperator.AFTER -> R.string.browse_books_operator_after
            BrowseYearOperator.AFTER_OR_EQUAL -> R.string.browse_books_operator_after_equal
            BrowseYearOperator.EQUAL -> R.string.browse_books_operator_equal
        }

/** What the chip of an applied value says (`BOOK-C6`): a name, and never an id. */
@Composable
internal fun textOf(active: BrowseActiveFilter): String =
    when (active) {
        is BrowseActiveFilter.Type -> stringResource(active.bookType.text)
        is BrowseActiveFilter.Year ->
            stringResource(R.string.browse_books_filter_year, stringResource(active.operator.text), active.year.toInt())
        is BrowseActiveFilter.IncludedTag -> active.tag.name ?: unknownTag()
        is BrowseActiveFilter.ExcludedTag ->
            stringResource(R.string.browse_books_filter_excluded, active.tag.name ?: unknownTag())
        is BrowseActiveFilter.Author ->
            active.author.name ?: stringResource(R.string.browse_books_filter_unknown_author)
        is BrowseActiveFilter.Sensitive -> stringResource(active.sensitive.text)
    }

/** Until the list that has the name is loaded. */
@Composable
private fun unknownTag(): String = stringResource(R.string.browse_books_filter_unknown_tag)

/** The colours of the chip of an applied value. */
internal val BrowseActiveFilter.tone: ChipTone
    get() =
        when (this) {
            is BrowseActiveFilter.Type -> ChipTone.Type
            is BrowseActiveFilter.Year -> ChipTone.Year
            is BrowseActiveFilter.IncludedTag -> ChipTone.Tag
            is BrowseActiveFilter.ExcludedTag -> ChipTone.Excluded
            is BrowseActiveFilter.Author -> ChipTone.Author
            is BrowseActiveFilter.Sensitive -> ChipTone.Sensitive
        }

/** What tells an applied value from the others, whatever its name is. */
internal val BrowseActiveFilter.id: String
    get() =
        when (this) {
            is BrowseActiveFilter.Type -> "type ${bookType.name}"
            is BrowseActiveFilter.Year -> "year ${operator.name} $year"
            is BrowseActiveFilter.IncludedTag -> "tag ${tag.labelId}"
            is BrowseActiveFilter.ExcludedTag -> "not ${tag.labelId}"
            is BrowseActiveFilter.Author -> "author ${author.labelId}"
            is BrowseActiveFilter.Sensitive -> "sensitive ${sensitive.name}"
        }
