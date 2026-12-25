package com.gatuno.features.settings

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The settings feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * about page; the hub is a placeholder until #575 builds it.
 */
class SettingsFeature :
    FeatureEntry by PlaceholderFeature(
        id = "settings",
        titleRes = R.string.settings_settings_title,
    ) {
    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.About -> ({ context -> AboutPage(context) })
            else -> null
        }
}
