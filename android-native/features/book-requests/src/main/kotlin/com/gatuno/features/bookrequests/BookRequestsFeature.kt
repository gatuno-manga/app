package com.gatuno.features.bookrequests

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The book-requests feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class BookRequestsFeature :
    FeatureEntry by PlaceholderFeature(
        id = "book-requests",
        titleRes = R.string.book_requests_book_requests_title,
    )
