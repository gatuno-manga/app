package com.gatuno.designsystem.image

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test

/** The cache over a decoder that counts its calls. */
class BlurhashCacheTest {
    private val decoded = mutableListOf<String>()

    /** A picture is any object here; a hash that starts with "!" is not a blurhash. */
    private fun cache(capacity: Int) =
        BlurhashCache(capacity) { hash ->
            decoded += hash
            if (hash.startsWith("!")) null else Any()
        }

    @Test
    fun a_second_slot_with_the_same_hash_does_not_decode_again() {
        val cache = cache(4)

        val first = cache.of("one")
        val second = cache.of("one")

        assertSame(first, second)
        assertEquals(listOf("one"), decoded)
    }

    @Test
    fun a_text_that_is_not_a_blurhash_is_decoded_once_too() {
        val cache = cache(4)

        assertNull(cache.of("!bad"))
        assertNull(cache.of("!bad"))

        assertEquals(listOf("!bad"), decoded)
    }

    @Test
    fun it_holds_no_more_than_its_capacity_and_drops_the_one_used_longest_ago() {
        val cache = cache(2)
        cache.of("one")
        cache.of("two")
        cache.of("one")

        cache.of("three")
        cache.of("one")
        cache.of("two")

        // "two" was dropped for "three" and "one" was kept, so only "two" is decoded twice.
        assertEquals(listOf("one", "two", "three", "two"), decoded)
    }

    @Test
    fun a_text_longer_than_any_blurhash_is_neither_decoded_nor_kept() {
        val cache = cache(4)

        assertNull(cache.of("0".repeat(BLURHASH_MAX_LENGTH + 1)))

        assertEquals(emptyList<String>(), decoded)
    }
}
