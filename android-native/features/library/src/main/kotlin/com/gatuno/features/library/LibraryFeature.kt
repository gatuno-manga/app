package com.gatuno.features.library

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The library feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class LibraryFeature :
    FeatureEntry by PlaceholderFeature(
        id = "library",
        titleRes = R.string.library_library_title,
    )
