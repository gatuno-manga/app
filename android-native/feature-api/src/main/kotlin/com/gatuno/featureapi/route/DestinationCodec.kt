package com.gatuno.featureapi.route

import com.gatuno.core.ffi.Destination

/**
 * The two-way codec between a [Route] and the UniFFI [Destination].
 *
 * Route fields are flat: a primitive, a string or an enum, which navigation-compose saves and
 * restores with no custom `NavType`. A nested closed type, such as a return target, is
 * flattened into such fields in the route that carries it, and no route type has a field of
 * another route type. An id travels as a string and is checked by its newtype on the way back.
 * So no file declares a `NavType` or passes a `typeMap`.
 *
 * [toRoute] is a `when` with no `else`, so a variant without a route fails the build.
 * [toDestination] answers `null`, never an exception, for a route whose content does not
 * convert (an id that fails its newtype check, a value saved by an older version): case (e) of
 * the navigation contract, where the host drops the entry.
 */
object DestinationCodec {
    fun toRoute(destination: Destination): Route =
        when (destination) {
            Destination.HOME -> HomeRoute
        }

    fun toDestination(route: Route): Destination? =
        runCatching {
            when (route) {
                HomeRoute -> Destination.HOME
            }
        }.getOrNull()
}
