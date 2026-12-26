package com.gatuno.core

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.config.DeviceIdCandidate
import com.gatuno.core.config.StoragePaths
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.AppConfig
import com.gatuno.core.ffi.BiometricPrompt
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.InternalException
import com.gatuno.core.ffi.PromptOutcome
import com.gatuno.core.ids.UserId
import com.gatuno.core.secrets.KeystoreSecretStore
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import java.io.File

@RunWith(AndroidJUnit4::class)
class CoreInstrumentedTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @get:Rule
    val temporary = TemporaryFolder(context.cacheDir)

    /** A `Core` built from a record over paths under a temporary directory. */
    private fun core(root: File = temporary.newFolder()): Core {
        val paths = StoragePaths.under(root)
        return Core(
            AppConfig(
                bootstrapDir = paths.bootstrapDir,
                settingsFile = paths.settingsFile,
                storeDir = paths.storeDir,
                coverDir = paths.coverDir,
                pageCacheDir = paths.pageCacheDir,
                downloadDir = paths.downloadDir,
                logDir = paths.logDir,
                storeTrash = paths.storeTrash,
                coverTrash = paths.coverTrash,
                pageCacheTrash = paths.pageCacheTrash,
                downloadTrash = paths.downloadTrash,
                logTrash = paths.logTrash,
                deviceIdCandidate = DeviceIdCandidate.from(null),
                secretStore = KeystoreSecretStore(root),
                biometricPrompt = NoUiPrompt,
                deviceStart = DeviceValues.startValues(context),
            ),
        )
    }

    @Test
    fun aCoreIsBuiltFromARecordOverTemporaryPaths() {
        val root = temporary.newFolder()
        core(root).use {
            assertTrue(File(StoragePaths.under(root).storeDir.value, "gatuno.db").isFile)
        }
    }

    @Test
    fun aRequestToAnUntrustedServerFailsWithTheTlsError() {
        PlatformVerifier.init(context)
        UntrustedTlsServer().use { server ->
            val built = core()
            assertThrows(ErrorCode.Tls::class.java) { runBlocking { built.probeRequest(server.url) } }
            assertTrue(server.connections > 0)
        }
    }

    @Test
    fun versionIsTheRustCoreVersion() {
        assertEquals(BuildConfig.RUST_CORE_VERSION, core().version())
    }

    @Test
    fun aRustPanicReachesKotlinAsAnException() {
        val thrown = assertThrows(InternalException::class.java) { core().probePanic() }
        assertTrue(thrown.message.orEmpty().contains("gatuno-probe"))
    }

    @Test
    fun platformVerifierInitialises() {
        PlatformVerifier.init(context)
    }

    @Test
    fun anIdRoundTripsAsItsValueClass() {
        val sent = UserId("123E4567-E89B-12D3-A456-426614174000")
        val received: UserId = core().probeEchoUserId(sent)
        assertEquals(UserId("123e4567-e89b-12d3-a456-426614174000"), received)
    }

    @Test
    fun anErrorCodeArrivesAsItsTypedSubclass() {
        val thrown =
            assertThrows(ErrorCode.NoServer::class.java) {
                core().probeFailWith(ErrorCode.NoServer())
            }
        assertTrue(thrown is ErrorCode)
    }
}

/** The port of a test with no Activity. */
internal object NoUiPrompt : BiometricPrompt {
    override suspend fun prompt(fallback: CredentialFallback): PromptOutcome = PromptOutcome.NO_UI
}
