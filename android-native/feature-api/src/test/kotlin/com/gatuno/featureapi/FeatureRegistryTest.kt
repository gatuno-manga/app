package com.gatuno.featureapi

import androidx.compose.runtime.Composable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.slot.FeatureSlot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Test

class FeatureRegistryTest {
    private val screenA: FeatureScreen = {}
    private val screenB: FeatureScreen = {}
    private val cover: @Composable (Core) -> Unit = {}

    private class Fake(
        override val id: String,
        private val screen: FeatureScreen? = null,
        private val cover: (@Composable (Core) -> Unit)? = null,
    ) : FeatureEntry {
        override fun screen(destination: Destination): FeatureScreen? = screen

        override fun slot(slot: FeatureSlot): (@Composable (Core) -> Unit)? = cover
    }

    @Test
    fun entries_are_sorted_by_id() {
        assertEquals(listOf("a", "b", "c"), FeatureRegistry(listOf(Fake("c"), Fake("a"), Fake("b"))).ids)
    }

    @Test
    fun a_duplicate_id_is_rejected() {
        assertThrows(IllegalArgumentException::class.java) { FeatureRegistry(listOf(Fake("a"), Fake("a"))) }
    }

    @Test
    fun a_non_kebab_id_is_rejected() {
        listOf("Upper", "-a", "a-", "a--b", "a_b", "").forEach { bad ->
            assertThrows(bad, IllegalArgumentException::class.java) { FeatureRegistry(listOf(Fake(bad))) }
        }
    }

    @Test
    fun a_destination_with_one_owner_returns_its_screen() {
        val registry = FeatureRegistry(listOf(Fake("a"), Fake("b", screen = screenA)))
        assertSame(screenA, registry.screen(Destination.Home))
    }

    @Test
    fun a_destination_with_no_owner_has_no_screen() {
        assertNull(FeatureRegistry(listOf(Fake("a"), Fake("b"))).screen(Destination.Home))
    }

    @Test
    fun a_destination_with_two_owners_fails() {
        val registry = FeatureRegistry(listOf(Fake("a", screen = screenA), Fake("b", screen = screenB)))
        assertThrows(IllegalStateException::class.java) { registry.screen(Destination.Home) }
    }

    @Test
    fun a_slot_with_one_owner_returns_its_composable() {
        val registry = FeatureRegistry(listOf(Fake("a"), Fake("b", cover = cover)))
        assertSame(cover, registry.slot(FeatureSlot.LockCover))
    }

    @Test
    fun a_slot_with_no_owner_has_none() {
        assertNull(FeatureRegistry(listOf(Fake("a"))).slot(FeatureSlot.LockCover))
    }

    @Test
    fun a_slot_with_two_owners_fails() {
        val registry = FeatureRegistry(listOf(Fake("a", cover = cover), Fake("b", cover = cover)))
        assertThrows(IllegalStateException::class.java) { registry.slot(FeatureSlot.LockCover) }
    }
}
