package com.gatuno.features.profile

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The profile feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * profile destination; who may open it is a line of the destination table (`USER-R1`).
 */
class ProfileFeature : FeatureEntry {
    override val id: String = "profile"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination == Destination.Profile) {
            { context -> ProfilePage(context) }
        } else {
            null
        }
}
