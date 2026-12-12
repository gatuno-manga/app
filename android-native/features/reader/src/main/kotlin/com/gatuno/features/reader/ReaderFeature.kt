package com.gatuno.features.reader

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The reader feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class ReaderFeature :
    FeatureEntry by PlaceholderFeature(
        id = "reader",
        titleRes = R.string.reader_title,
    )
