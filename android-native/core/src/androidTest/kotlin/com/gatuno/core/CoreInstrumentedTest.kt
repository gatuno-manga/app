package com.gatuno.core

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.InternalException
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
}
