package com.gatuno.features.welcome

import androidx.lifecycle.ViewModel
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.NetworkKind
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeDevice
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** A ViewModel over [Core], as a screen's is: it gets the device object from the accessor. */
private class NetworkViewModel(
    private val core: Core,
) : ViewModel() {
    fun report(kind: NetworkKind) = core.device().setNetwork(kind)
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

        NetworkViewModel(core).report(NetworkKind.METERED)

        assertEquals(listOf(NetworkKind.METERED), device.kinds)
    }

    @Test
    fun `the accessors return fakes and a fake core answers its version`() {
        val core = FakeCore()

        assertEquals("fake", core.version())
        assertEquals(core.device(), core.device())
    }
}
