package com.gatuno.devicetests

import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import org.junit.Assert.assertEquals

/** What the device reaches the internet over; the loopback, where [FakeApi] is, stays in each case. */
internal enum class Bearer {
    /** Wi-Fi, not metered. */
    WIFI,

    /** Mobile data, metered. */
    MOBILE_DATA,

    /** No network. */
    NONE,
}

/** The network of the device, which a test takes away and gives back. */
internal class DeviceNetwork(
    private val app: InstalledApp,
) {
    private val connectivity by lazy { app.context.getSystemService(ConnectivityManager::class.java) }

    /**
     * Switches the device to [bearer] and waits until the system uses it, validated as WorkManager
     * asks. The Wi-Fi of the emulator sometimes hangs as it connects, for minutes, and connects at
     * once when it is switched off and on again: each new try does that.
     */
    fun use(bearer: Bearer) {
        app.shell("svc data ${if (bearer == Bearer.NONE) "disable" else "enable"}")
        var tries = 0
        while (now() != bearer && tries++ < TRIES) {
            app.shell("svc wifi disable")
            if (bearer == Bearer.WIFI) app.shell("svc wifi enable")
            awaitFor(TRY_NANOS, bearer)
        }
        assertEquals("the network this test needs is not there", bearer, now())
    }

    private fun awaitFor(
        nanos: Long,
        bearer: Bearer,
    ) {
        val end = System.nanoTime() + nanos
        while (now() != bearer && System.nanoTime() < end) Thread.sleep(POLL_MILLIS)
    }

    /** The bearer now, or null for a network that is none of them or not validated yet. */
    private fun now(): Bearer? {
        val network = connectivity.activeNetwork ?: return Bearer.NONE
        val capabilities = connectivity.getNetworkCapabilities(network) ?: return null
        val isUnmetered = capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)
        return when {
            !capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED) -> null
            isUnmetered && capabilities.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) -> Bearer.WIFI
            !isUnmetered && capabilities.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR) -> Bearer.MOBILE_DATA
            else -> null
        }
    }

    private companion object {
        const val TRIES = 6
        const val TRY_NANOS = 15_000_000_000L
        const val POLL_MILLIS = 250L
    }
}
