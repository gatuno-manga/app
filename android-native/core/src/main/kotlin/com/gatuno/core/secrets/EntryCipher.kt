package com.gatuno.core.secrets

import com.gatuno.core.ffi.SecretStoreFailure
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The file format of one entry: one byte of IV length, the IV, then the AES-GCM ciphertext with its
 * tag. The owner and the name are authenticated data, so a file moved to another name fails the tag.
 */
internal object EntryCipher {
    private const val TRANSFORMATION = "AES/GCM/NoPadding"
    private const val TAG_BITS = 128

    fun seal(
        key: SecretKey,
        aad: ByteArray,
        value: ByteArray,
    ): ByteArray {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key)
        cipher.updateAAD(aad)
        val sealed = cipher.doFinal(value)
        return byteArrayOf(cipher.iv.size.toByte()) + cipher.iv + sealed
    }

    /** Decrypts a stored file; a file that is not in the format is [SecretStoreFailure.Invalidated]. */
    fun open(
        key: SecretKey,
        aad: ByteArray,
        stored: ByteArray,
    ): ByteArray {
        val ivLength = stored.firstOrNull()?.toInt() ?: 0
        if (ivLength <= 0 || stored.size <= 1 + ivLength) throw SecretStoreFailure.Invalidated()
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(TAG_BITS, stored, 1, ivLength))
        cipher.updateAAD(aad)
        return cipher.doFinal(stored, 1 + ivLength, stored.size - 1 - ivLength)
    }
}
