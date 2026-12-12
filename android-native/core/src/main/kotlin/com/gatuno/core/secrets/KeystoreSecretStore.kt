package com.gatuno.core.secrets

import android.security.keystore.KeyPermanentlyInvalidatedException
import com.gatuno.core.ffi.SecretAddress
import com.gatuno.core.ffi.SecretOwner
import com.gatuno.core.ffi.SecretStore
import com.gatuno.core.ffi.SecretStoreFailure
import java.io.File
import java.io.IOException
import java.nio.file.AtomicMoveNotSupportedException
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import java.security.GeneralSecurityException
import java.security.UnrecoverableKeyException
import javax.crypto.AEADBadTagException
import javax.crypto.SecretKey

/**
 * The secret store over the Android Keystore.
 *
 * [root] is credential-encrypted storage (`Context.noBackupFilesDir`), so a secret is readable
 * after the first unlock; the file of an entry is `root/<owner>/<name>`, holding the IV and the
 * AES-GCM ciphertext. A write goes to a temporary file, is synced and renamed into place, so a
 * failure keeps the previous value.
 *
 * A permanently invalidated key, a missing key with stored ciphertext, a failed authentication
 * tag and an unreadable entry read as [SecretStoreFailure.Invalidated]; every other exception is
 * [SecretStoreFailure.Transient]. Nothing here logs or reports a value: [onFailure] gets the owner,
 * the entry name and the kind only.
 */
class KeystoreSecretStore(
    private val root: File,
    private val keys: OwnerKeys = KeystoreOwnerKeys(),
    private val onFailure: (SecretOwner, String?, SecretStoreFailure) -> Unit = { _, _, _ -> },
) : SecretStore {
    override fun read(address: SecretAddress): ByteArray? =
        guarded(address.owner, address.name) { readEntry(address.owner, address.name) }

    override fun write(
        address: SecretAddress,
        value: ByteArray,
    ) = guarded(address.owner, address.name) { writeEntry(address.owner, address.name, value) }

    override fun delete(address: SecretAddress) =
        guarded(address.owner, address.name) {
            val file = entry(address.owner, address.name)
            if (!file.delete() && file.exists()) throw IOException("delete failed")
        }

    override fun clearOwner(owner: SecretOwner) =
        guarded(owner, null) {
            ownerDir(owner).listFiles()?.forEach { if (!it.delete() && it.exists()) throw IOException("clear failed") }
            keys.delete(owner)
        }

    private fun readEntry(
        owner: SecretOwner,
        name: String,
    ): ByteArray? {
        val file = entry(owner, name)
        if (!file.isFile) return null
        val key = keys.find(owner) ?: throw SecretStoreFailure.Invalidated()
        return EntryCipher.open(key, aad(owner, name), file.readBytes())
    }

    private fun writeEntry(
        owner: SecretOwner,
        name: String,
        value: ByteArray,
    ) {
        val dir = ownerDir(owner)
        val key = keys.find(owner) ?: createKey(owner, dir)
        val sealed = EntryCipher.seal(key, aad(owner, name), value)
        if (!dir.isDirectory && !dir.mkdirs()) throw IOException("mkdirs failed")
        // `.tmp` is not a valid name character, so it cannot clash with an entry.
        val temporary = File(dir, "$name.tmp")
        temporary.outputStream().use {
            it.write(sealed)
            it.fd.sync()
        }
        move(temporary, entry(owner, name))
    }

    /** A missing key with entries left behind means the key was lost: clear the owner first. */
    private fun createKey(
        owner: SecretOwner,
        dir: File,
    ): SecretKey {
        if (dir.listFiles().orEmpty().any { !it.name.endsWith(TEMPORARY) }) throw SecretStoreFailure.Invalidated()
        return keys.create(owner)
    }

    private fun <T> guarded(
        owner: SecretOwner,
        name: String?,
        action: () -> T,
    ): T =
        try {
            synchronized(this) { action() }
        } catch (failure: SecretStoreFailure) {
            onFailure(owner, name, failure)
            throw failure
        } catch (
            @Suppress("TooGenericExceptionCaught") exception: Exception,
        ) {
            val mapped = classify(exception)
            onFailure(owner, name, mapped)
            throw mapped
        }

    private fun ownerDir(owner: SecretOwner) = File(root, ownerName(owner))

    private fun entry(
        owner: SecretOwner,
        name: String,
    ) = File(ownerDir(owner), name)

    private companion object {
        const val TEMPORARY = ".tmp"
    }
}

private fun move(
    from: File,
    to: File,
) {
    try {
        Files.move(from.toPath(), to.toPath(), StandardCopyOption.ATOMIC_MOVE)
    } catch (_: AtomicMoveNotSupportedException) {
        Files.move(from.toPath(), to.toPath(), StandardCopyOption.REPLACE_EXISTING)
    }
}

private fun classify(exception: Exception): SecretStoreFailure =
    when (exception) {
        is KeyPermanentlyInvalidatedException,
        is UnrecoverableKeyException,
        is AEADBadTagException,
        -> SecretStoreFailure.Invalidated()
        is GeneralSecurityException, is IOException -> SecretStoreFailure.Transient()
        else -> SecretStoreFailure.Transient()
    }

private fun aad(
    owner: SecretOwner,
    name: String,
) = "${ownerName(owner)}/$name".toByteArray()
