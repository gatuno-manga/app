package com.gatuno.featureapi

import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class FeatureRegistryTest {
    private class Fake(
        override val id: String,
        private val outcome: Result<Unit> = Result.success(Unit),
        private val wiped: MutableList<String> = mutableListOf(),
    ) : FeatureEntry {
        override val settingsRows: List<SettingsRow> = listOf(SettingsRow(id, titleRes = 0, route = id))

        override fun NavGraphBuilder.registerRoutes(navController: NavController) = Unit

        override fun wipe(): Result<Unit> {
            wiped += id
            return outcome
        }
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
    fun settings_rows_are_collected_from_every_entry() {
        assertEquals(listOf("a", "b"), FeatureRegistry(listOf(Fake("b"), Fake("a"))).settingsRows.map { it.id })
    }

    @Test
    fun wipe_all_runs_every_entry_and_reports_the_first_failure() {
        val wiped = mutableListOf<String>()
        val first = IllegalStateException("first")
        val registry =
            FeatureRegistry(
                listOf(
                    Fake("a", wiped = wiped),
                    Fake("b", Result.failure(first), wiped),
                    Fake("c", Result.failure(IllegalStateException("second")), wiped),
                    Fake("d", wiped = wiped),
                ),
            )
        val result = registry.wipeAll()
        assertEquals(listOf("a", "b", "c", "d"), wiped)
        assertSame(first, result.exceptionOrNull())
    }

    @Test
    fun wipe_all_of_clean_entries_succeeds() {
        assertTrue(FeatureRegistry(listOf(Fake("a"))).wipeAll().isSuccess)
    }
}
