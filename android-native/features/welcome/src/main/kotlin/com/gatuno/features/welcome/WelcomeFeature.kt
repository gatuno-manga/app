package com.gatuno.features.welcome

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The welcome feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built; it owns the welcome destination, which a first start
 * shows (the shell starts there while no server is saved).
 */
class WelcomeFeature :
    FeatureEntry by PlaceholderFeature(
        id = "welcome",
        titleRes = R.string.welcome_welcome_title,
        destinations = setOf(Destination.Welcome),
    )
