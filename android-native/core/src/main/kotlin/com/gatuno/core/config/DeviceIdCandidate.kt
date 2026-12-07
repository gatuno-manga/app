package com.gatuno.core.config

import com.gatuno.core.ids.DeviceId
import java.nio.ByteBuffer
import java.security.MessageDigest
import java.util.UUID

/**
 * The device id the shell offers Rust on the first start. Rust stores it in the bootstrap file
 * and ignores the candidate afterwards, so this never reads or writes that file.
 */
object DeviceIdCandidate {
    // Masks on the high and low 64 bits of the UUID: the version nibble is bits 12-15 of the
    // high half, the variant is the top two bits of the low half.
    private const val VERSION_MASK = 0xF000L
    private const val VERSION_5 = 0x5000L
    private const val VARIANT_MASK = -0x4000000000000000L
    private const val VARIANT_RFC_4122 = Long.MIN_VALUE

    /**
     * SHA-256 of the trimmed [androidId], its first 16 bytes as a UUID with the version 5 and
     * RFC 4122 variant bits set; a random version 4 UUID when it is null or blank. Unlike
     * v0.4.1 the hash has no `gatuno:device:` prefix (decided in #384).
     */
    fun from(androidId: String?): DeviceId {
        val trimmed = androidId?.trim().orEmpty()
        return if (trimmed.isEmpty()) {
            DeviceId(UUID.randomUUID().toString())
        } else {
            DeviceId(derive(trimmed))
        }
    }

    private fun derive(androidId: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(androidId.toByteArray(Charsets.UTF_8))
        val buffer = ByteBuffer.wrap(digest)
        val high = (buffer.long and VERSION_MASK.inv()) or VERSION_5
        val low = (buffer.long and VARIANT_MASK.inv()) or VARIANT_RFC_4122
        return UUID(high, low).toString()
    }
}
