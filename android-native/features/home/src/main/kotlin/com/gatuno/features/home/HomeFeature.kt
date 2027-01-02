package com.gatuno.features.home

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.features.home.latest.LatestReadsScreen

/**
 * The home feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * home destination, the root of the Início tab, and the reading history behind "View all" of
 * continue reading.
 */
class HomeFeature : FeatureEntry {
    override val id: String = "home"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.Home -> ({ context -> HomeScreen(context) })
            Destination.LatestReads -> ({ context -> LatestReadsScreen(context) })
            else -> null
        }
}
