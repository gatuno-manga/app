package com.gatuno.features.books

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The books feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class BooksFeature :
    FeatureEntry by PlaceholderFeature(
        id = "books",
        titleRes = R.string.books_title,
    )
