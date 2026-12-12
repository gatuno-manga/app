package com.gatuno.featureapi.route

import kotlinx.serialization.Serializable

/**
 * The Kotlin route of a destination: one type per variant of the UniFFI `Destination`, with the
 * same inputs. The UniFFI type is neither `Parcelable` nor `@Serializable`, so it cannot be a
 * navigation-compose route; these are. #408 adds a type here, and a case in [DestinationCodec],
 * for each variant it adds.
 */
sealed interface Route

/** The home screen. */
@Serializable
data object HomeRoute : Route
