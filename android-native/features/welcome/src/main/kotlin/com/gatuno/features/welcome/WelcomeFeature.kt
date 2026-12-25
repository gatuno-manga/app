package com.gatuno.features.welcome

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The welcome feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns
 * the welcome destination, which a first start shows (the shell starts there while no server is
 * saved). The feature has no Rust crate: the screen calls the first set-up command of the app crate.
 */
class WelcomeFeature : FeatureEntry {
    override val id: String = "welcome"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination == Destination.Welcome) {
            { context -> WelcomeScreen(context) }
        } else {
            null
        }
}
