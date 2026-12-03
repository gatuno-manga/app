package com.gatuno.features.home

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The home feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class HomeFeature :
    FeatureEntry by PlaceholderFeature(
        id = "home",
        titleRes = R.string.home_title,
    )
