package com.gatuno.features.welcome

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The welcome feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class WelcomeFeature :
    FeatureEntry by PlaceholderFeature(
        id = "welcome",
        titleRes = R.string.welcome_welcome_title,
    )
