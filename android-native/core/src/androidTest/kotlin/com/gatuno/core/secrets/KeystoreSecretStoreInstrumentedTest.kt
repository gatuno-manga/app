package com.gatuno.core.secrets

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gatuno.core.ffi.SecretAddress
import com.gatuno.core.ffi.SecretOwner
import com.gatuno.core.ffi.SecretStoreFailure
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

/** The store over the real Android Keystore: write, restart, read, clear, lost key, write again. */
@RunWith(AndroidJUnit4::class)
class KeystoreSecretStoreInstrumentedTest {
    private lateinit var root: File
    private val keys = KeystoreOwnerKeys()

    @Before
    fun setUp() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        root = File(context.noBackupFilesDir, "gatuno-secret-test").apply { deleteRecursively() }
        SecretOwner.entries.forEach(keys::delete)
    }

    @After
    fun tearDown() {
        root.deleteRecursively()
        SecretOwner.entries.forEach(keys::delete)
    }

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
}
