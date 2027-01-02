package com.gatuno.features.bookrequests

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.features.bookrequests.components.organisms.RequestForm
import com.gatuno.features.bookrequests.components.organisms.RequestsList

/**
 * The book-requests feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns
 * the list of the user's requests and the form of a new one (`REQ-R1`, `REQ-R2`).
 */
class BookRequestsFeature : FeatureEntry {
    override val id: String = "book-requests"

    private val sent = RequestSent()

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.RequestsList -> ({ context -> RequestsListScreen(context, sent) })
            Destination.RequestForm -> ({ context -> RequestFormScreen(context, sent) })
            else -> null
        }
}
