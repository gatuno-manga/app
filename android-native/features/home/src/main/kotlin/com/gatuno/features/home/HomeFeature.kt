package com.gatuno.features.home

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The home feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * home destination, the root of the Início tab.
 */
class HomeFeature : FeatureEntry {
    override val id: String = "home"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination == Destination.Home) {
            { context -> HomeScreen(context) }
        } else {
            null
        }
}
