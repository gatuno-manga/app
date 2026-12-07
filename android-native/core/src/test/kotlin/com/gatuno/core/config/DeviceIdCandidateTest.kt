package com.gatuno.core.config

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class DeviceIdCandidateTest {
    private val uuid = Regex("[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}")

    @Test
    fun anAndroidIdMapsToItsSha256AsAVersion5Uuid() {
        // sha256("abc123") starts 6ca13d52ca70..., so the version nibble becomes 5 and the
        // variant byte 0xa0.
        assertEquals("6ca13d52-ca70-5883-a0f0-bb101e425a89", DeviceIdCandidate.from("abc123").value)
    }

    @Test
    fun theAndroidIdIsTrimmedBeforeHashing() {
        assertEquals(DeviceIdCandidate.from("abc123"), DeviceIdCandidate.from("  abc123\n"))
    }

    @Test
    fun aMissingOrBlankAndroidIdGivesARandomVersion4Uuid() {
        listOf(null, "", "   ").forEach { missing ->
            val id = DeviceIdCandidate.from(missing).value
            assertTrue(id, uuid.matches(id))
            assertEquals('4', id[14])
            assertNotEquals(id, DeviceIdCandidate.from(missing).value)
        }
    }
}
