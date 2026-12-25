package com.gatuno.app.shell

import com.gatuno.core.ffi.Destination
import com.gatuno.core.ffi.Guard
import com.gatuno.core.ffi.Mounting
import com.gatuno.core.ffi.destinationGuard
import com.gatuno.core.ffi.destinationIsSettingsDetail
import com.gatuno.core.ffi.destinationMounting
import com.gatuno.core.ffi.tabDestinations

/**
 * The destination table of the app crate (#408) as the shell reads it: which destinations are the
 * tabs, where a destination is mounted and who may open it. The shell holds none of it itself.
 * The functions behind [RustDestinationTable] are native, so a JVM test passes a table of its own.
 */
internal interface DestinationTable {
    /** The tab destinations, in the order of the bar. */
    fun tabs(): List<Destination>

    fun mounting(destination: Destination): Mounting

    fun guard(destination: Destination): Guard

    /** Whether [destination] is a detail of the settings hub, which list-detail draws beside it (#594). */
    fun isSettingsDetail(destination: Destination): Boolean
}

/** The table of the Rust core. */
internal object RustDestinationTable : DestinationTable {
    override fun tabs(): List<Destination> = tabDestinations()

    override fun mounting(destination: Destination): Mounting = destinationMounting(destination)

    override fun guard(destination: Destination): Guard = destinationGuard(destination)

    override fun isSettingsDetail(destination: Destination): Boolean = destinationIsSettingsDetail(destination)
}
