package com.gatuno.features.browse

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The browse feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class BrowseFeature :
    FeatureEntry by PlaceholderFeature(
        id = "browse",
        titleRes = R.string.browse_books_title,
    )
