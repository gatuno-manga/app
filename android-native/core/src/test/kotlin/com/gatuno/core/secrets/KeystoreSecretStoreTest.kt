package com.gatuno.core.secrets

import com.gatuno.core.ffi.SecretAddress
import com.gatuno.core.ffi.SecretOwner
import com.gatuno.core.ffi.SecretStoreFailure
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/** The store's logic over software AES keys; the real Keystore has its own instrumented test. */
class KeystoreSecretStoreTest {
    @get:Rule
    val folder = TemporaryFolder()

    private class SoftwareKeys : OwnerKeys {
        val made = mutableMapOf<SecretOwner, SecretKey>()

        override fun find(owner: SecretOwner): SecretKey? = made[owner]

        override fun create(owner: SecretOwner): SecretKey =
            KeyGenerator
                .getInstance("AES")
                .apply { init(256) }
                .generateKey()
                .also { made[owner] = it }

        override fun delete(owner: SecretOwner) {
            made.remove(owner)
        }
    }

    private val keys = SoftwareKeys()
    private val failures = mutableListOf<String>()

    private fun store(root: java.io.File = folder.root) =
        KeystoreSecretStore(root, keys) { owner, name, failure ->
            failures +=
                "$owner/$name/${failure::class.simpleName}"
        }

    @Test
    fun aMissingEntryReadsAsNull() {
        assertNull(store().read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun aWrittenValueReadsBackFromAFreshInstance() {
        store().write(SecretAddress(SecretOwner.SESSION, "token"), "abc".toByteArray())
        assertArrayEquals("abc".toByteArray(), store().read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun theFileHoldsNoPlaintext() {
        store().write(SecretAddress(SecretOwner.SESSION, "token"), "plain-value".toByteArray())
        val bytes = folder.root.resolve("session/token").readBytes()
        assertFalse(String(bytes, Charsets.ISO_8859_1).contains("plain-value"))
    }

    @Test
    fun anOverwriteReplacesAndADeleteRemoves() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "one".toByteArray())
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "two".toByteArray())
        assertArrayEquals("two".toByteArray(), store.read(SecretAddress(SecretOwner.SESSION, "token")))
        store.delete(SecretAddress(SecretOwner.SESSION, "token"))
        store.delete(SecretAddress(SecretOwner.SESSION, "token"))
        assertNull(store.read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun clearingAnOwnerKeepsTheOther() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "a".toByteArray())
        store.write(SecretAddress(SecretOwner.PREFERENCES, "lock"), "b".toByteArray())
        store.clearOwner(SecretOwner.SESSION)
        assertNull(store.read(SecretAddress(SecretOwner.SESSION, "token")))
        assertArrayEquals("b".toByteArray(), store.read(SecretAddress(SecretOwner.PREFERENCES, "lock")))
    }

    @Test
    fun aMissingKeyWithStoredCiphertextIsInvalidatedAndClearingThenWritingStartsOver() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "a".toByteArray())
        keys.made.clear()
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "token")) }
        assertThrows(SecretStoreFailure.Invalidated::class.java) {
            store.write(SecretAddress(SecretOwner.SESSION, "other"), "x".toByteArray())
        }
        store.clearOwner(SecretOwner.SESSION)
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "b".toByteArray())
        assertArrayEquals("b".toByteArray(), store.read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun aTamperedFileFailsTheTagAsInvalidated() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "abcdef".toByteArray())
        val file = folder.root.resolve("session/token")
        file.writeBytes(file.readBytes().also { it[it.size - 1] = (it[it.size - 1] + 1).toByte() })
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "token")) }
    }

    @Test
    fun aTruncatedFileIsInvalidated() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "abcdef".toByteArray())
        folder.root.resolve("session/token").writeBytes(byteArrayOf(12, 1, 2))
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "token")) }
    }

    @Test
    fun anEntryCannotBeMovedToAnotherName() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "abc".toByteArray())
        folder.root.resolve("session/token").copyTo(folder.root.resolve("session/refresh"))
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "refresh")) }
    }

    @Test
    fun aFailedWriteKeepsThePreviousValueAndIsTransient() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "old".toByteArray())
        // A directory where the temporary file goes makes the write fail after the encryption.
        folder.root.resolve("session/token.tmp").mkdir()
        assertThrows(SecretStoreFailure.Transient::class.java) {
            store.write(SecretAddress(SecretOwner.SESSION, "token"), "new".toByteArray())
        }
        assertArrayEquals("old".toByteArray(), store.read(SecretAddress(SecretOwner.SESSION, "token")))
    }

    @Test
    fun aFailureReportsOwnerNameAndKindButNeverTheValue() {
        val store = store()
        store.write(SecretAddress(SecretOwner.SESSION, "token"), "hunter2".toByteArray())
        keys.made.clear()
        assertThrows(
            SecretStoreFailure.Invalidated::class.java,
        ) { store.read(SecretAddress(SecretOwner.SESSION, "token")) }
        assertEquals(listOf("SESSION/token/Invalidated"), failures)
        assertTrue(failures.none { it.contains("hunter2") })
    }
}
