package com.gatuno.core.device

import android.app.Activity
import android.app.Application
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Handler
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.AppState
import com.gatuno.core.ffi.CanAuthenticate
import com.gatuno.core.ffi.Lifecycle
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.testing.fakes.FakeDevice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadow.api.Shadow
import org.robolectric.shadows.ShadowBiometricManager
import org.robolectric.shadows.ShadowConnectivityManager
import org.robolectric.shadows.ShadowNetwork
import org.robolectric.shadows.ShadowNetworkCapabilities

/** A `Device` that keeps what the shell supplied, in the order it came. */
private class RecordingDevice : FakeDevice() {
    val calls = mutableListOf<String>()

    override fun setLifecycle(
        state: AppState,
        elapsed: ElapsedRealtime,
    ) {
        calls += "lifecycle $state ${elapsed.value}"
    }

    override fun setNetwork(kind: NetworkKind) {
        calls += "network $kind"
    }

    override fun setCanAuthenticate(value: CanAuthenticate) {
        calls += "authenticate $value"
    }
}

/** A connectivity service that refuses the default network, and its callback, while [refuses] is set. */
@Implements(ConnectivityManager::class)
class RefusingConnectivityManager : ShadowConnectivityManager() {
    @Implementation
    override fun registerDefaultNetworkCallback(networkCallback: ConnectivityManager.NetworkCallback) {
        if (refuses) throw SecurityException("no ACCESS_NETWORK_STATE")
        super.registerDefaultNetworkCallback(networkCallback)
    }

    @Implementation
    override fun getActiveNetwork(): Network? {
        if (refuses) throw SecurityException("not the package of the caller")
        return super.getActiveNetwork()
    }

    companion object {
        @Volatile
        var refuses = false
    }
}

/**
 * The values of a process over the platform Robolectric fakes and a recording `Device`: what
 * [DeviceSupply.start] registers and sends, and what the Activity callbacks turn into.
 */
@RunWith(RobolectricTestRunner::class)
class DeviceSupplyTest {
    private val application: Application = ApplicationProvider.getApplicationContext()
    private val connectivity = shadowOf(application.getSystemService(ConnectivityManager::class.java))
    private val biometrics: ShadowBiometricManager =
        Shadow.extract(application.getSystemService(BiometricManager::class.java))
    private val device = RecordingDevice()
    private var now = 0UL

    /** Posts to the main looper, as the supply of the process does. */
    private val supply =
        DeviceSupply(clock = { now }, afterThisPass = { check -> Handler(Looper.getMainLooper()).post(check) })

    private fun endThePass() = shadowOf(Looper.getMainLooper()).idle()

    /**
     * What the platform answers from now on: a strong biometric, or nothing at all. The fake
     * answers every kind of authenticator alike, so "the screen lock alone" cannot be scripted.
     */
    private fun biometricEnrolled() {
        biometrics.setCanAuthenticate(true)
        biometrics.setAuthenticatorType(Authenticators.BIOMETRIC_STRONG)
    }

    private fun nothingToAuthenticateWith() {
        biometrics.setCanAuthenticate(false)
        biometrics.setAuthenticatorType(0)
    }

    /** Registers and starts, as the application class and then the accessor do. */
    private fun registerAndStart() {
        supply.register(application)
        supply.start(application, device, supply.startValues(application))
    }

    @Test
    fun aStartWithNoRegistrationFailsAndSuppliesNothing() {
        val values = supply.startValues(application)

        assertThrows(IllegalStateException::class.java) { supply.start(application, device, values) }

        assertEquals(0, connectivity.networkCallbacks.size)
        assertEquals(emptyList<String>(), device.calls)
    }

    @Test
    fun aSecondStartFailsAndRegistersNoSecondNetworkCallback() {
        registerAndStart()
        val second = RecordingDevice()

        assertThrows(IllegalStateException::class.java) {
            supply.start(application, second, supply.startValues(application))
        }

        assertEquals(1, connectivity.networkCallbacks.size)
        assertEquals(emptyList<String>(), second.calls)
    }

    @Test
    fun theStartRegistersOneNetworkCallbackAndWhatTheSystemReportsReachesTheDevice() {
        registerAndStart()
        device.calls.clear()
        val watch = connectivity.networkCallbacks.single()
        val wifi = ShadowNetwork.newInstance(1)
        val unmetered = ShadowNetworkCapabilities.newInstance()
        shadowOf(unmetered).addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)

        watch.onCapabilitiesChanged(wifi, unmetered)
        // The same network with the same kind again is no change.
        watch.onCapabilitiesChanged(wifi, unmetered)
        watch.onCapabilitiesChanged(ShadowNetwork.newInstance(2), ShadowNetworkCapabilities.newInstance())
        watch.onLost(wifi)

        assertEquals(listOf("network UNMETERED", "network METERED", "network NONE"), device.calls)
    }

    /** What the system says of the default network before `Core` is built, with no callback yet (#864). */
    @Test
    fun theNetworkAtTheStartIsTheDefaultOneAndOneThatCannotBeReadIsMetered() {
        val system = application.getSystemService(ConnectivityManager::class.java)
        val read = { supply.startValues(application).network }
        val network = requireNotNull(system.activeNetwork)
        val unmetered = ShadowNetworkCapabilities.newInstance()
        shadowOf(unmetered).addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED)

        connectivity.setNetworkCapabilities(network, unmetered)
        assertEquals(NetworkKind.UNMETERED, read())
        connectivity.setNetworkCapabilities(network, ShadowNetworkCapabilities.newInstance())
        assertEquals(NetworkKind.METERED, read())
        connectivity.setNetworkCapabilities(network, null)
        assertEquals(NetworkKind.METERED, read())
        connectivity.setDefaultNetworkActive(false)
        connectivity.setActiveNetworkInfo(null)
        assertEquals(NetworkKind.NONE, read())
    }

    @Test
    @Config(shadows = [RefusingConnectivityManager::class])
    fun aReadOfTheNetworkTheSystemRefusesIsMetered() {
        RefusingConnectivityManager.refuses = true
        try {
            assertEquals(NetworkKind.METERED, supply.startValues(application).network)
        } finally {
            RefusingConnectivityManager.refuses = false
        }
    }

    @Test
    fun whatTheDeviceCanAuthenticateWithIsSuppliedAtTheStartAndAgainOnEveryResume() {
        supply.register(application)
        nothingToAuthenticateWith()
        val values = supply.startValues(application)
        assertEquals(CanAuthenticate.NOTHING, values.canAuthenticate)

        // It changed while Core was being built.
        biometricEnrolled()
        supply.start(application, device, values)
        assertEquals(listOf("authenticate BIOMETRIC_ENROLLED"), device.calls)

        nothingToAuthenticateWith()
        val activity = Robolectric.buildActivity(Activity::class.java).setup()
        assertEquals("authenticate NOTHING", device.calls.last())

        biometricEnrolled()
        activity.pause().resume()
        assertEquals("authenticate BIOMETRIC_ENROLLED", device.calls.last())
    }

    @Test
    fun anActivityStartedBeforeTheStartIsTheStartValueAndItsStopReachesTheDevice() {
        supply.register(application)
        now = 5UL
        val activity = Robolectric.buildActivity(Activity::class.java).setup()

        val values = supply.startValues(application)
        assertEquals(Lifecycle(AppState.FOREGROUND, ElapsedRealtime(5UL)), values.lifecycle)
        supply.start(application, device, values)
        now = 9UL
        activity.pause().stop()

        assertEquals(listOf("lifecycle BACKGROUND 9"), device.calls.filter { it.startsWith("lifecycle") })
    }

    @Test
    fun anActivityThatStartsWhileCoreIsBeingBuiltIsReportedAtTheStart() {
        supply.register(application)
        val values = supply.startValues(application)
        now = 3UL
        Robolectric.buildActivity(Activity::class.java).setup()

        supply.start(application, device, values)

        assertEquals(listOf("lifecycle FOREGROUND 3"), device.calls.filter { it.startsWith("lifecycle") })
    }

    @Test
    fun anActivityRecreatedForAConfigurationChangeNeverReportsBackground() {
        registerAndStart()
        now = 1UL
        val activity = Robolectric.buildActivity(Activity::class.java).setup()
        now = 2UL

        activity.recreate()
        endThePass()

        assertEquals(listOf("lifecycle FOREGROUND 1"), device.calls.filter { it.startsWith("lifecycle") })
        now = 4UL
        activity.pause().stop()
        assertEquals("lifecycle BACKGROUND 4", device.calls.last { it.startsWith("lifecycle") })
    }

    @Test
    @Config(shadows = [RefusingConnectivityManager::class])
    fun aRefusedNetworkCallbackLeavesNothingSuppliedAndALaterStartWorks() {
        supply.register(application)
        nothingToAuthenticateWith()
        val values = supply.startValues(application)

        RefusingConnectivityManager.refuses = true
        try {
            assertThrows(SecurityException::class.java) { supply.start(application, device, values) }
        } finally {
            RefusingConnectivityManager.refuses = false
        }
        now = 6UL
        Robolectric.buildActivity(Activity::class.java).setup()

        // Neither the lifecycle nor the resume reached the device of the start that threw.
        assertEquals(emptyList<String>(), device.calls)
        supply.start(application, device, values)
        assertEquals(listOf("lifecycle FOREGROUND 6", "authenticate NOTHING"), device.calls)
    }
}
