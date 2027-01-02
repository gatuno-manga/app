package com.gatuno.features.library

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The library feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns
 * the library destination, the root of the Biblioteca tab. In v1.0.0 that is the page of every
 * download, by book (#986).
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
