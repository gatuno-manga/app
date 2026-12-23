package com.gatuno.core.secrets

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import com.gatuno.core.ffi.SecretOwner
import java.security.KeyStore
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/** The encryption key of each owner. One key per owner, so losing one keeps the other. */
interface OwnerKeys {
    /** The owner's key, or null when there is none. */
    fun find(owner: SecretOwner): SecretKey?

    /** Creates the owner's key, replacing none: callers check [find] first. */
    fun create(owner: SecretOwner): SecretKey

    /** Deletes the owner's key; a missing key is success. */
    fun delete(owner: SecretOwner)
}

/**
 * Keys in the Android Keystore. No user-authentication requirement, so a Worker can decrypt after
 * the first unlock while the screen is locked.
 */
class KeystoreOwnerKeys : OwnerKeys {
    private fun store(): KeyStore = KeyStore.getInstance(PROVIDER).apply { load(null) }

    override fun find(owner: SecretOwner): SecretKey? = store().getKey(ownerKeyAlias(owner), null) as SecretKey?

    override fun create(owner: SecretOwner): SecretKey =
        KeyGenerator
            .getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
            .apply { init(ownerKeySpec(owner)) }
            .generateKey()

    override fun delete(owner: SecretOwner) {
        val keys = store()
        if (keys.containsAlias(ownerKeyAlias(owner))) keys.deleteEntry(ownerKeyAlias(owner))
    }

    private companion object {
        const val PROVIDER = "AndroidKeyStore"
    }
}

private const val KEY_BITS = 256

private fun ownerKeyAlias(owner: SecretOwner): String = "gatuno.secret.${ownerName(owner)}"

/**
 * What the owner's key is made from: AES-256 for GCM, with nothing that ties its use to the
 * user. It asks for no user authentication, no unlocked device, no user presence and no
 * confirmation, and it has no validity dates, so the token is readable while the device is
 * locked (`AUTH-C11`). `OwnerKeySpecTest` pins every one of these: a background sync or download
 * Worker depends on them.
 */
internal fun ownerKeySpec(owner: SecretOwner): KeyGenParameterSpec =
    KeyGenParameterSpec
        .Builder(ownerKeyAlias(owner), KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
        .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
        .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
        .setKeySize(KEY_BITS)
        .setUserAuthenticationRequired(false)
        .build()

/** The name of the owner in an alias and a directory; the same as the Rust `Owner::as_str`. */
internal fun ownerName(owner: SecretOwner): String =
    when (owner) {
        SecretOwner.SESSION -> "session"
        SecretOwner.PREFERENCES -> "preferences"
    }
