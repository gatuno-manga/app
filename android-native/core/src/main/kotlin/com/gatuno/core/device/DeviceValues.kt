package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Bundle
import android.os.SystemClock
import com.gatuno.core.ffi.DeviceInterface
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.core.ffi.StartValues

/**
 * Supplies the values behind `gatuno-device`: the lifecycle from the started Activities, the
 * network from the connectivity callback, and "device can authenticate" again on every resume.
 *
 * It has two steps, because the first Activity starts before `Core` is built (#652):
 *
 * 1. The application class calls [register], before any Activity starts. From then on the
 *    started Activities are counted, with nobody to tell yet.
 * 2. The code that builds `Core` takes [startValues] for the config record and, once `Core`
 *    is built, calls [start] with the `Device` object `Core` holds, once per process. It is
 *    the same code whether a Worker or an Activity asked for `Core` first.
 *
 * It talks to the `Device` object it is given and never calls the `Core` accessor. Nothing
 * here waits: every call is safe on the main thread, and [start] runs on the thread that built
 * `Core`.
 */
object DeviceValues : Application.ActivityLifecycleCallbacks {
    private val foreground = ForegroundTracker(clock = { SystemClock.elapsedRealtime().toULong() })
    private var registered = false

    @Volatile
    private var device: DeviceInterface? = null

    /**
     * Starts counting the started Activities. The application class calls it in `onCreate`: an
     * Activity that started before the call is never counted. Safe to call again: it registers
     * once.
     */
    @Synchronized
    fun register(application: Application) {
        if (registered) return
        application.registerActivityLifecycleCallbacks(this)
        registered = true
    }

    /**
     * The values at start: the lifecycle the started Activities give now (background in a
     * process a Worker started), no network known yet, and what the device can do now.
     *
     * [start] reports the lifecycle only when it is no longer the one given here, so the code
     * that builds the `Core` of the process takes the values right before it builds.
     */
    fun startValues(context: Context): StartValues =
        StartValues(
            lifecycle = foreground.startValue(),
            network = NetworkKind.NONE,
            canAuthenticate = DeviceAuthentication.read(context),
        )

    /**
     * Starts supplying values to [device], the object the `Core` of this process holds. The
     * lifecycle goes out when it changed since [startValues]; the network and "device can
     * authenticate" go out at once.
     *
     * Only the code that built `Core` calls it, once per process: a second call fails.
     */
    fun start(
        context: Context,
        device: DeviceInterface,
    ) {
        foreground.attach(device::setLifecycle)
        this.device = device
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        connectivity.registerDefaultNetworkCallback(NetworkWatch(device))
        device.setCanAuthenticate(DeviceAuthentication.read(context))
    }

    override fun onActivityStarted(activity: Activity) = foreground.activityStarted()

    override fun onActivityStopped(activity: Activity) = foreground.activityStopped()

    /** Before [start] there is nobody to tell; [start] reads the value itself. */
    override fun onActivityResumed(activity: Activity) {
        device?.setCanAuthenticate(DeviceAuthentication.read(activity.applicationContext))
    }

    /** The system calls it on one thread, in order, so the last network needs no lock. */
    private class NetworkWatch(
        private val device: DeviceInterface,
    ) : ConnectivityManager.NetworkCallback() {
        private var lastKind: NetworkKind? = null
        private var lastNetwork: Network? = null

        override fun onAvailable(network: Network) = Unit

        override fun onCapabilitiesChanged(
            network: Network,
            capabilities: NetworkCapabilities,
        ) {
            val kind = NetworkKinds.of(capabilities)
            if (kind != lastKind || network != lastNetwork) report(kind, network)
        }

        override fun onLost(network: Network) = report(NetworkKind.NONE, null)

        private fun report(
            kind: NetworkKind,
            network: Network?,
        ) {
            lastKind = kind
            lastNetwork = network
            device.setNetwork(kind)
        }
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
}
