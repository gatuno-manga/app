package com.gatuno.designsystem.image

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The decoder against pictures decoded by the reference implementation (the `blurhash` Python
 * package, a port of the original Swift one) at 4 by 3 pixels, written as RRGGBB row by row.
 */
class BlurhashTest {
    private fun decoded(hash: String): List<String> {
        val pixels = decodeBlurhash(hash, 4, 3)
        assertNotNull(hash, pixels)
        return pixels!!.argb.map { "%08X".format(it) }
    }

    private fun opaque(vararg rgb: String): List<String> = rgb.map { "FF$it" }

    @Test
    fun a_hash_of_one_component_is_its_average_colour_everywhere() {
        assertEquals(List(12) { "FFD51E78" }, decoded("00OZZy"))
    }

    @Test
    fun a_hash_of_four_by_three_components_decodes_as_the_reference_does() {
        assertEquals(
            opaque(
                "87A4B1",
                "A1ADB1",
                "B5B4AB",
                "A0ACAE",
                "7C9AA9",
                "94949A",
                "A49186",
                "92989B",
                "7C909A",
                "908684",
                "A38268",
                "948C86",
            ),
            decoded("LEHV6nWB2yk8pyo0adR*.7kCMdnj"),
        )
    }

    @Test
    fun a_second_hash_decodes_as_the_reference_does() {
        assertEquals(
            opaque(
                "B076A3",
                "A777B8",
                "7664A9",
                "A74F7E",
                "958EB4",
                "6D8AC6",
                "71758F",
                "956C6D",
                "91A199",
                "5C99B2",
                "648187",
                "77746C",
            ),
            decoded("LGF5]+Yk^6#M@-5c,1J5@[or[Q6."),
        )
    }

    @Test
    fun the_picture_is_32_by_32_unless_asked_otherwise() {
        val pixels = decodeBlurhash("LEHV6nWB2yk8pyo0adR*.7kCMdnj")!!
        assertEquals(32, pixels.width)
        assertEquals(32, pixels.height)
        assertEquals(32 * 32, pixels.argb.size)
    }

    @Test
    fun the_largest_header_nine_by_nine_components_decodes() {
        // Digit 80 is "|": nine columns and nine rows, so 4 + 2 * 81 digits.
        val hash = "|0OZZy" + "00".repeat(80)
        assertEquals(BLURHASH_MAX_LENGTH, hash.length)
        assertNotNull(decodeBlurhash(hash))
    }

    @Test
    fun a_text_that_is_not_a_blurhash_decodes_to_nothing() {
        // Empty, shorter than the header, a length its header does not announce (one digit
        // short, one too many), a character outside the alphabet, and headers that announce
        // ten rows: digit 81 ("}", one column) and digit 82 ("~", two columns), each with the
        // length it announces.
        val tenRowsOfOne = "}0OZZy" + "00".repeat(9)
        val tenRowsOfTwo = "~0OZZy" + "00".repeat(19)
        val malformed =
            listOf(
                "",
                "00OZZ",
                "LEHV6nWB2yk8pyo0adR*.7kCMdn",
                "00OZZy0",
                "LEHV6nWB2yk8pyo0adR*.7kCMd j",
                tenRowsOfOne,
                tenRowsOfTwo,
            )
        for (text in malformed) {
            assertNull(text, decodeBlurhash(text))
        }
    }
}
