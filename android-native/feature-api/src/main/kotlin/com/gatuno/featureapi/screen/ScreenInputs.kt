package com.gatuno.featureapi.screen

import androidx.lifecycle.SavedStateHandle
import androidx.navigation.toRoute
import com.gatuno.featureapi.route.Route
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerializationStrategy
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.AbstractEncoder
import kotlinx.serialization.modules.EmptySerializersModule
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.serializer

/**
 * The inputs of a screen (#587): the route of its back-stack entry, read from the saved state of
 * the entry. They are all that is saved of a screen, so they hold what opens it again after
 * process death and never a secret or a state of the Rust core.
 *
 * Build one with [screenInputs] from the `SavedStateHandle` of the entry, or with
 * [screenInputsOf] in a test.
 */
class ScreenInputs<R : Route>
    @PublishedApi
    internal constructor(
        private val saved: SavedStateHandle,
        private val serializer: KSerializer<R>,
        read: () -> R,
    ) {
        /** The inputs now: those of the destination, or the last ones [replace] was given. */
        var current: R = read()
            private set

        /**
         * Makes [route] the inputs, here and in the saved state of the entry, so a screen built
         * again after process death opens where the user was (the reader on its last page).
         */
        fun replace(route: R) {
            saved.writeRoute(serializer, route)
            current = route
        }
    }

/**
 * The inputs of the screen whose saved state this is, as its route type [R]. The route is read
 * with `toRoute` and no `typeMap`: route fields are flat (`DestinationCodec`).
 */
inline fun <reified R : Route> SavedStateHandle.screenInputs(): ScreenInputs<R> =
    ScreenInputs(this, serializer<R>()) { toRoute<R>() }

/** Inputs that hold [route], with no back-stack entry behind them: for a test of a ViewModel. */
inline fun <reified R : Route> screenInputsOf(route: R): ScreenInputs<R> =
    SavedStateHandle().apply { writeRoute(serializer<R>(), route) }.screenInputs()

/** Saves [route] field by field, where `toRoute` reads it. */
@PublishedApi
internal fun <R : Route> SavedStateHandle.writeRoute(
    serializer: KSerializer<R>,
    route: R,
) = serializer.serialize(RouteFields(this), route)

/**
 * Writes each field of a route under its own name, as navigation-compose keeps the arguments of
 * an entry, so `toRoute` reads back the route that was written. Fields are flat, so a value is
 * stored as it is: a primitive, a string or an enum.
 */
@OptIn(ExperimentalSerializationApi::class)
private class RouteFields(
    private val saved: SavedStateHandle,
) : AbstractEncoder() {
    override val serializersModule: SerializersModule = EmptySerializersModule()

    private var field = ""

    override fun encodeElement(
        descriptor: SerialDescriptor,
        index: Int,
    ): Boolean {
        field = descriptor.getElementName(index)
        return true
    }

    override fun encodeValue(value: Any) {
        saved[field] = value
    }

    override fun encodeNull() {
        saved[field] = null
    }

    /** An enum is saved as its constant, not as the index the default writes. */
    override fun <T> encodeSerializableValue(
        serializer: SerializationStrategy<T>,
        value: T,
    ) {
        saved[field] = value
    }
}
