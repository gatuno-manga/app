package com.gatuno.features.welcome

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.featureapi.route.HomeRoute
import com.gatuno.featureapi.screen.ScreenInputs
import com.gatuno.featureapi.screen.ScreenViewModel
import com.gatuno.featureapi.screen.screenInputsOf
import com.gatuno.testing.FakeCore
import com.gatuno.testing.assertClosesItsHandles
import com.gatuno.testing.fakes.FakeDevice
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/**
 * A ViewModel over [Core] with no screen object, as the screen of a Kotlin-only feature has: it
 * extends the base class of `:feature-api` and sends its command to an object of the accessor.
 */
private class NetworkViewModel(
    core: Core,
    inputs: ScreenInputs<HomeRoute>,
) : ScreenViewModel<HomeRoute>(core, inputs) {
    fun report(kind: NetworkKind) = command { core.device().setNetwork(kind) }
}

private class RecordingDevice : FakeDevice() {
    val kinds = mutableListOf<NetworkKind>()

    override fun setNetwork(kind: NetworkKind) {
        kinds += kind
    }
}

/** Shows a screen test needs no Rust library: `FakeCore` and its fakes never load it. */
@RunWith(RobolectricTestRunner::class)
class FakeCoreTest {
    @Test
    fun `a ViewModel calls an overridden method of a fake from an accessor`() {
        val device = RecordingDevice()
        val core = FakeCore().apply { this.device = device }

        NetworkViewModel(core, screenInputsOf(HomeRoute)).report(NetworkKind.METERED)

        assertEquals(listOf(NetworkKind.METERED), device.kinds)
    }

    @Test
    fun `a ViewModel with no screen object passes the close check and sends nothing after it`() {
        val device = RecordingDevice()
        val viewModel = NetworkViewModel(FakeCore().apply { this.device = device }, screenInputsOf(HomeRoute))

        assertClosesItsHandles(viewModel)
        viewModel.report(NetworkKind.METERED)

        assertEquals(emptyList<NetworkKind>(), device.kinds)
    }

    @Test
    fun `the accessors return fakes and a fake core answers its version`() {
        val core = FakeCore()

        assertEquals("fake", core.version())
        assertEquals(core.device(), core.device())
    }
}
