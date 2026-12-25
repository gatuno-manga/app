package com.gatuno.core.device

import android.content.Context
import android.net.ConnectivityManager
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

    /**
     * The kind of the default network now, for the start of the process: the callback tells only
     * after `Core` is built, and until then a chapter that waits for Wi-Fi must not see "no network",
     * which holds nothing back (#864). A network that is there and cannot be read counts as metered,
     * so that nothing is spent on a guess; the callback corrects it.
     */
    fun now(context: Context): NetworkKind =
        try {
            val connectivity = context.getSystemService(ConnectivityManager::class.java)
            val network = connectivity.activeNetwork
            if (network == null) {
                NetworkKind.NONE
            } else {
                connectivity.getNetworkCapabilities(network)?.let(::of) ?: NetworkKind.METERED
            }
        } catch (_: SecurityException) {
            NetworkKind.METERED
        }
}
