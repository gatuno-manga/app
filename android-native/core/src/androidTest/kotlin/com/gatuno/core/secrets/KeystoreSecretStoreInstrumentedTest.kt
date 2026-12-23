package com.gatuno.core.secrets

import android.security.keystore.KeyInfo
import android.security.keystore.KeyProperties
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.SecretAddress
import com.gatuno.core.ffi.SecretOwner
import com.gatuno.core.ffi.SecretStoreFailure
import com.gatuno.core.start.secretsDirectory
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory

/**
 * The store over the real Android Keystore: write, restart, read, clear, lost key, write again.
 *
 * Two tests stand for "readable while the device is locked" (`AUTH-C11`), which no test here can
 * exercise: one reads what the Keystore says of each key, the other where the entries are.
 */
@RunWith(AndroidJUnit4::class)
class KeystoreSecretStoreInstrumentedTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private lateinit var root: File
    private val keys = KeystoreOwnerKeys()

    @Before
    fun setUp() {
        root = File(context.noBackupFilesDir, "gatuno-secret-test").apply { deleteRecursively() }
        SecretOwner.entries.forEach(keys::delete)
    }

    @After
    fun tearDown() {
        root.deleteRecursively()
        SecretOwner.entries.forEach(keys::delete)
    }

    /** What the Keystore reports of a key it holds. */
    private fun info(key: SecretKey): KeyInfo =
        SecretKeyFactory.getInstance(key.algorithm, KEYSTORE).getKeySpec(key, KeyInfo::class.java) as KeyInfo

    private fun newInstance() = KeystoreSecretStore(root, keys)

    @Test
    fun aSecretWrittenBeforeARestartIsReadAfterIt() {
        newInstance().write(SecretAddress(SecretOwner.SESSION, "token"), "abc".toByteArray())
        assertArrayEquals("abc".toByteArray(), newInstance().read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun clearingAnOwnerRemovesItsEntriesAndKeepsTheOther() {
        val store = newInstance()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "a".toByteArray())
        store.write(SecretAddress(SecretOwner.PREFERENCES, "lock"), "b".toByteArray())
        store.clearOwner(SecretOwner.SESSION)
        assertNull(store.read(SecretAddress(SecretOwner.SESSION, "token")))
        assertArrayEquals("b".toByteArray(), store.read(SecretAddress(SecretOwner.PREFERENCES, "lock")))
    }

    @Test
    fun aDeletedKeyReadsAsInvalidatedAndAWriteAfterClearingWorks() {
        val store = newInstance()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "a".toByteArray())
        keys.delete(SecretOwner.SESSION)
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "token")) }
        store.clearOwner(SecretOwner.SESSION)
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "b".toByteArray())
        assertArrayEquals("b".toByteArray(), store.read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun theKeyOfEachOwnerNeedsNoUserAndIsNotBoundToAnUnlockedDevice() {
        val store = newInstance()
        SecretOwner.entries.forEach { owner ->
            store.write(SecretAddress(owner, "entry"), "a".toByteArray())
            val key = keys.find(owner)
            assertNotNull(key)
            val info = info(key!!)
            assertFalse(info.isUserAuthenticationRequired)
            assertFalse(info.isUserConfirmationRequired)
            assertFalse(info.isTrustedUserPresenceRequired)
            assertNull(info.keyValidityStart)
            assertNull(info.keyValidityForOriginationEnd)
            assertNull(info.keyValidityForConsumptionEnd)
            assertEquals(KeyProperties.UNRESTRICTED_USAGE_COUNT, info.remainingUsageCount)
            // `KeyInfo` does not report the unlocked-device binding, so this is the specification
            // the key above was made from, as the platform of the device reads it.
            assertFalse(ownerKeySpec(owner).isUnlockedDeviceRequired)
        }
    }

    @Test
    fun theEntriesAreInCredentialProtectedStorageThatBackupSkips() {
        val directory = secretsDirectory(context)
        try {
            KeystoreSecretStore(directory, keys).write(SecretAddress(SecretOwner.SESSION, "token"), "a".toByteArray())
            val entry = File(directory, "session/token").canonicalFile
            assertTrue(entry.isFile)
            // Credential-protected storage is open from the first unlock until the device restarts,
            // also while the screen is locked; device-protected storage would mean direct boot.
            assertFalse(context.isDeviceProtectedStorage)
            assertTrue(entry.startsWith(context.noBackupFilesDir.canonicalFile))
            assertTrue(entry.startsWith(File(context.applicationInfo.dataDir).canonicalFile))
            assertFalse(entry.startsWith(File(context.applicationInfo.deviceProtectedDataDir).canonicalFile))
        } finally {
            // The directory production uses: only this test writes there.
            directory.deleteRecursively()
        }
    }

    private companion object {
        const val KEYSTORE = "AndroidKeyStore"
    }
}
