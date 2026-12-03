package com.gatuno.features.reading

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The reading feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class ReadingFeature :
    FeatureEntry by PlaceholderFeature(
        id = "reading",
        titleRes = R.string.reading_title,
    )
