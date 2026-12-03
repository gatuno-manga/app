package com.gatuno.features.downloads

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The downloads feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class DownloadsFeature :
    FeatureEntry by PlaceholderFeature(
        id = "downloads",
        titleRes = R.string.downloads_title,
    )
