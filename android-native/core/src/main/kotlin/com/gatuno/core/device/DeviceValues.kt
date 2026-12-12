package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Bundle
import android.os.SystemClock
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.CanAuthenticate
import com.gatuno.core.ffi.DeviceInterface
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.core.ffi.StartValues

/**
 * Supplies the values behind `gatuno-device`: the lifecycle from the started Activities, the
 * network from the connectivity callback, and "device can authenticate" again on every resume.
 *
 * It talks to the `Device` object only; it never calls the `Core` accessor, so it can run before
 * `Core` is built by a Worker or an Activity. Nothing starts it yet: the code that builds `Core`
 * calls [start] once with the object it holds.
 */
class DeviceValues(
    private val context: Context,
    private val device: DeviceInterface,
) : Application.ActivityLifecycleCallbacks {
    private val foreground =
        ForegroundTracker(clock = { SystemClock.elapsedRealtime().toULong() }, onChange = device::setLifecycle)
    private var lastKind: NetworkKind? = null
    private var lastNetwork: Network? = null

    /** Starts supplying values; the current ones go out at once. */
    fun start(application: Application) {
        application.registerActivityLifecycleCallbacks(this)
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        connectivity.registerDefaultNetworkCallback(NetworkWatch())
        device.setCanAuthenticate(readCanAuthenticate(context))
    }

    override fun onActivityStarted(activity: Activity) = foreground.activityStarted()

    override fun onActivityStopped(activity: Activity) = foreground.activityStopped()

    override fun onActivityResumed(activity: Activity) = device.setCanAuthenticate(readCanAuthenticate(context))

    private fun report(
        kind: NetworkKind,
        network: Network?,
    ) {
        lastKind = kind
        lastNetwork = network
        device.setNetwork(kind)
    }

    private inner class NetworkWatch : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) = Unit

        override fun onCapabilitiesChanged(
            network: Network,
            capabilities: NetworkCapabilities,
        ) {
            val kind = NetworkKinds.of(capabilities)
            if (kind != lastKind || network != lastNetwork) report(kind, network)
        }

        override fun onLost(network: Network) = report(NetworkKind.NONE, null)
    }

    override fun onActivityCreated(
        activity: Activity,
        savedInstanceState: Bundle?,
    ) = Unit

    override fun onActivityPaused(activity: Activity) = Unit

    override fun onActivitySaveInstanceState(
        activity: Activity,
        outState: Bundle,
    ) = Unit

    override fun onActivityDestroyed(activity: Activity) = Unit

    companion object {
        /** The values at start: background, no network known yet, and what the device can do now. */
        fun startValues(context: Context): StartValues =
            StartValues(
                lifecycle = Lifecycle(AppState.BACKGROUND, ElapsedRealtime(SystemClock.elapsedRealtime().toULong())),
                network = NetworkKind.NONE,
                canAuthenticate = readCanAuthenticate(context),
            )

        /** Biometric enrolled, else the screen lock alone, else nothing. */
        fun readCanAuthenticate(context: Context): CanAuthenticate {
            val manager = context.getSystemService(BiometricManager::class.java)
            return when {
                manager.canAuthenticate(Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS ->
                    CanAuthenticate.BIOMETRIC_ENROLLED
                manager.canAuthenticate(Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS ->
                    CanAuthenticate.DEVICE_CREDENTIAL_ONLY
                else -> CanAuthenticate.NOTHING
            }
        }
    }
}
