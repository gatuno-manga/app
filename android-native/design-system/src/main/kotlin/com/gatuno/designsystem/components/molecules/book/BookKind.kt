package com.gatuno.designsystem.components.molecules.book

import androidx.annotation.StringRes
import com.gatuno.designsystem.R

/**
 * The kind of a book as the book molecules show it. A book whose kind the server did not give is
 * drawn without a badge, so it has no entry here.
 */
enum class BookKind(
    @param:StringRes internal val label: Int,
) {
    Manga(R.string.book_type_manga),
    Manhwa(R.string.book_type_manhwa),
    Manhua(R.string.book_type_manhua),
    Book(R.string.book_type_book),
    Other(R.string.book_type_other),
}
