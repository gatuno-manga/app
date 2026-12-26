package com.gatuno.features.bookdetails

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The book details feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns
 * the details of a book.
 */
class BookDetailsFeature : FeatureEntry {
    override val id: String = "book-details"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination is Destination.BookDetails) {
            { context -> BookDetailsScreen(destination.bookId, context) }
        } else {
            null
        }
}
