package com.gatuno.features.sync

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The sync feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class SyncFeature :
    FeatureEntry by PlaceholderFeature(
        id = "sync",
        titleRes = R.string.sync_title,
    )
