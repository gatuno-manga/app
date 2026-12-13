package com.gatuno.features.settings

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The settings feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class SettingsFeature :
    FeatureEntry by PlaceholderFeature(
        id = "settings",
        titleRes = R.string.settings_settings_title,
    )
