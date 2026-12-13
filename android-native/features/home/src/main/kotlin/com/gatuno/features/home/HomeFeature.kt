package com.gatuno.features.home

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The home feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built; it owns the home destination.
 */
class HomeFeature :
    FeatureEntry by PlaceholderFeature(
        id = "home",
        titleRes = R.string.home_home_title,
        destinations = setOf(Destination.HOME),
    )
