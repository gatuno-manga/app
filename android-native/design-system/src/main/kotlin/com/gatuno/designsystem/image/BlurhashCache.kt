package com.gatuno.designsystem.image

/**
 * The decoded pictures of the last [capacity] blurhashes that were asked for, so that a grid that
 * scrolls does not decode the hash of a slot each time it comes back. A text that is not a
 * blurhash is remembered as such. Every picture has the same size, so the hash alone is the key.
 *
 * It is bounded and in memory only. A blurhash decodes to the same picture whatever server sent
 * it, so nothing in it belongs to a server.
 */
internal class BlurhashCache<T : Any>(
    private val capacity: Int,
    private val decode: (String) -> T?,
) {
    private class Decoded<T>(
        val picture: T?,
    )

    private val decoded =
        object : LinkedHashMap<String, Decoded<T>>(capacity, LOAD_FACTOR, true) {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Decoded<T>>): Boolean =
                size > capacity
        }

    /** The picture of [hash], decoded now when it is not held; null when it is not a blurhash. */
    @Synchronized
    fun of(hash: String): T? {
        // No blurhash is longer, so such a text is neither decoded nor kept as a key.
        if (hash.length > BLURHASH_MAX_LENGTH) return null
        return decoded.getOrPut(hash) { Decoded(decode(hash)) }.picture
    }

    private companion object {
        const val LOAD_FACTOR = 0.75f
    }
}
