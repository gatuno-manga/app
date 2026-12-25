package com.gatuno.features.browse

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The browse feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * books list, the root of the Livros tab, with or without a launch intent.
 */
class BrowseFeature : FeatureEntry {
    override val id: String = "browse"

    override fun screen(destination: Destination): FeatureScreen? =
        if (destination is Destination.Browse) {
            { context -> BooksScreen(context) }
        } else {
            null
        }
}
