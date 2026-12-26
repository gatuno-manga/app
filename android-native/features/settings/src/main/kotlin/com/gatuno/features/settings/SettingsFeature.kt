package com.gatuno.features.settings

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The settings feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * settings list, the about page and the download rules page, none with a guard (`SET-R1`, `SET-R2`).
 */
class SettingsFeature : FeatureEntry {
    override val id: String = "settings"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.SettingsHub -> ({ context -> SettingsHubPage(context) })
            Destination.About -> ({ context -> AboutPage(context) })
            Destination.DownloadRules -> ({ context -> DownloadRulesPage(context) })
            else -> null
        }
}
