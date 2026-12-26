package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import com.gatuno.core.ffi.DeviceInterface
import com.gatuno.core.ffi.Lifecycle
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
 *    is built, calls [start] with the `Device` object `Core` holds and those same values, once
 *    per process. It is the same code whether a Worker or an Activity asked for `Core` first.
 *
 * It talks to the `Device` object it is given and never calls the `Core` accessor. Nothing
 * here waits: every call is safe on the main thread, and [start] runs on the thread that built
 * `Core`.
 */
object DeviceValues {
    private val mainLoop = Handler(Looper.getMainLooper())
    private val process =
        DeviceSupply(
            clock = { SystemClock.elapsedRealtime().toULong() },
            afterThisPass = { check -> mainLoop.post(check) },
        )

    /**
     * Starts counting the started Activities. The application class calls it in `onCreate`: an
     * Activity that started before the call is never counted. Safe to call again: it registers
     * once.
     */
    fun register(application: Application) = process.register(application)

    /**
     * The values at start: the lifecycle the started Activities give now (background in a
     * process a Worker started), the default network, and what the device can do now. It only
     * reads.
     */
    fun startValues(context: Context): StartValues = process.startValues(context)

    /** The last change of the lifecycle that was, or will be, supplied. */
    fun lifecycle(): Lifecycle = process.foreground.current()

    /**
     * Starts supplying values to [device], the object the `Core` of this process holds, which
     * was built with [builtWith]. The lifecycle goes out when it is no longer the one of
     * [builtWith]; "device can authenticate" goes out at once and the network as soon as the
     * system reports it.
     *
     * Only the code that built `Core` calls it, once per process. It throws, and supplies
     * nothing, when [register] was never called, when it was already called, or when the
     * system refuses the network callback (`ACCESS_NETWORK_STATE` is missing from the
     * manifest). Each is a mistake of the build: the accessor throws it to every caller.
     */
    fun start(
        context: Context,
        device: DeviceInterface,
        builtWith: StartValues,
    ) = process.start(context, device, builtWith)
}

/**
 * The values of one process; [DeviceValues] holds the only one outside a test. [clock] reads
 * the elapsed realtime and [afterThisPass] runs a check after the Activity callbacks being
 * handled now, as [ForegroundTracker] needs it.
 */
internal class DeviceSupply(
    clock: () -> ULong,
    afterThisPass: (() -> Unit) -> Unit,
) : Application.ActivityLifecycleCallbacks {
    val foreground = ForegroundTracker(clock, afterThisPass)
    private var registered = false

    @Volatile
    private var device: DeviceInterface? = null

    @Synchronized
    fun register(application: Application) {
        if (registered) return
        application.registerActivityLifecycleCallbacks(this)
        registered = true
    }

    fun startValues(context: Context): StartValues =
        StartValues(
            lifecycle = foreground.current(),
            network = NetworkKinds.now(context),
            canAuthenticate = DeviceAuthentication.read(context),
        )

    /**
     * The checks come first and the one call the system can refuse comes next, so a throw
     * leaves nothing supplied: no network callback, no lifecycle and no [device].
     */
    @Synchronized
    fun start(
        context: Context,
        device: DeviceInterface,
        builtWith: StartValues,
    ) {
        check(registered) { "DeviceValues.register was not called by the application class" }
        check(this.device == null) { "DeviceValues is already started" }
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        connectivity.registerDefaultNetworkCallback(NetworkWatch(device))
        foreground.attach(builtWith.lifecycle, device::setLifecycle)
        this.device = device
        device.setCanAuthenticate(DeviceAuthentication.read(context))
    }

    override fun onActivityStarted(activity: Activity) = foreground.activityStarted()

    override fun onActivityStopped(activity: Activity) {
        if (activity.isChangingConfigurations) {
            foreground.activityStoppedForRecreation()
        } else {
            foreground.activityStopped()
        }
    }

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
