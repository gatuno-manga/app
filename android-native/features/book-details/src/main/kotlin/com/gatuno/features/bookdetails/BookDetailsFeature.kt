package com.gatuno.features.bookdetails

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The book details feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class BookDetailsFeature :
    FeatureEntry by PlaceholderFeature(
        id = "book-details",
        titleRes = R.string.book_details_title,
    )
