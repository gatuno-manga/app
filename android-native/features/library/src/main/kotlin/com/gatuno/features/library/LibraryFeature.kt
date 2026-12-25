package com.gatuno.features.library

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The library feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns
 * the library destination, the root of the Biblioteca tab. The feature has no Rust crate and no
 * ViewModel: in v1.0.0 the screen is a "coming soon" placeholder (`LIB-G1`).
 */
class LibraryFeature : FeatureEntry {
    override val id: String = "library"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination == Destination.Library) {
            { context -> LibraryScreen(context) }
        } else {
            null
        }
}
