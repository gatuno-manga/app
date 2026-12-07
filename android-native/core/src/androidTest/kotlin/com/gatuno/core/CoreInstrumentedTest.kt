package com.gatuno.core

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.InternalException
import com.gatuno.core.ids.UserId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class CoreInstrumentedTest {
    @Test
    fun versionIsTheRustCoreVersion() {
        assertEquals(BuildConfig.RUST_CORE_VERSION, Core().version())
    }

    @Test
    fun aRustPanicReachesKotlinAsAnException() {
        val thrown = assertThrows(InternalException::class.java) { Core().probePanic() }
        assertTrue(thrown.message.orEmpty().contains("gatuno-probe"))
    }

    @Test
    fun platformVerifierInitialises() {
        PlatformVerifier.init(InstrumentationRegistry.getInstrumentation().targetContext)
    }

    @Test
    fun anIdRoundTripsAsItsValueClass() {
        val sent = UserId("123E4567-E89B-12D3-A456-426614174000")
        val received: UserId = Core().probeEchoUserId(sent)
        assertEquals(UserId("123e4567-e89b-12d3-a456-426614174000"), received)
    }

    @Test
    fun anErrorCodeArrivesAsItsTypedSubclass() {
        val thrown =
            assertThrows(ErrorCode.NoServer::class.java) {
                Core().probeFailWith(ErrorCode.NoServer())
            }
        assertTrue(thrown is ErrorCode)
    }
}
