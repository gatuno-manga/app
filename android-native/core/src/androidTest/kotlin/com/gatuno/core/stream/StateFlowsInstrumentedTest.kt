package com.gatuno.core.stream

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.config.DeviceIdCandidate
import com.gatuno.core.config.StoragePaths
import com.gatuno.core.device.DeviceValues
import com.gatuno.core.ffi.AppConfig
import com.gatuno.core.ffi.AuthState
import com.gatuno.core.ffi.BiometricPrompt
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import com.gatuno.core.ffi.Reachability
import com.gatuno.core.secrets.KeystoreSecretStore
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.async
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import kotlin.time.Duration.Companion.seconds

/**
 * The round trip of a watchable value through the real library (#381): Rust calls the Kotlin
 * listener on a thread of its runtime, and the flow hands the value to the collector.
 */
@RunWith(AndroidJUnit4::class)
class StateFlowsInstrumentedTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext

    @get:Rule
    val temporary = TemporaryFolder(context.cacheDir)

    /**
     * A `Core` with no server and nobody signed in, over paths under a temporary directory.
     *
     * App code never calls `Core(...)` (detekt: `NoGeneratedObjectConstruction`); this test does,
     * like `CoreInstrumentedTest`, because it needs the real library with a known start state
     * and it closes the `Core` itself, which the process-wide accessor never does. Several in
     * one process are fine here: each has its own runtime and paths, and only the log sinks are
     * shared, installed by the first one.
     */
    private fun core(): Core {
        val root = temporary.newFolder()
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
    fun theAuthStateOfANewCoreIsCollectedAndTheCollectorCancels() {
        core().use { built ->
            // `first` cancels the collector after one item, which cancels the Rust subscription.
            val state = runBlocking { withTimeout(LIMIT) { built.session().authState().first() } }

            assertEquals(AuthState.SignedOut, state)
        }
    }

    @Test
    fun aCollectorThatComesAfterAnotherLeftGetsTheCurrentReachability() {
        core().use { built ->
            val reachability = built.http().reachability()
            val seen = runBlocking { withTimeout(LIMIT) { listOf(reachability.first(), reachability.first()) } }

            // No server is set, so no probe runs and the value stays as it starts.
            assertEquals(listOf(Reachability.REACHABLE, Reachability.REACHABLE), seen)
        }
    }

    @Test
    fun theFlowCompletesWhenTheCoreIsClosed() {
        val built = core()
        val states = built.session().authState()
        val seen =
            runBlocking {
                withTimeout(LIMIT) {
                    val tookFirst = CompletableDeferred<Unit>()
                    val collector = async { states.onEach { tookFirst.complete(Unit) }.toList() }
                    tookFirst.await()
                    // Closing the core stops its runtime, which tells every listener `closed`.
                    built.close()
                    collector.await()
                }
            }

        assertEquals(listOf<AuthState>(AuthState.SignedOut), seen)
    }

    private companion object {
        /** Only reached when the bridge is broken. */
        val LIMIT = 30.seconds
    }
}

/** The port of a test with no Activity. */
private object NoUiPrompt : BiometricPrompt {
    override suspend fun prompt(fallback: CredentialFallback): PromptOutcome = PromptOutcome.NO_UI
}
