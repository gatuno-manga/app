package com.gatuno.core.device

import android.net.NetworkCapabilities
import com.gatuno.core.ffi.NetworkKind

/** Maps what the platform reports about the default network to the value Rust watches. */
object NetworkKinds {
    /** Unmetered when the network says so, metered otherwise; there is no network at all as [NetworkKind.NONE]. */
    fun of(capabilities: NetworkCapabilities?): NetworkKind =
        when {
            capabilities == null -> NetworkKind.NONE
            capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) -> NetworkKind.UNMETERED
            else -> NetworkKind.METERED
        }
}
