package com.gatuno.featureapi

import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import com.gatuno.testing.setContentWithNavHost
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.ServiceLoader

/**
 * Runs in every feature module (the convention plugin adds this directory to its test
 * source set), so a new feature gets the contract checked without writing a test.
 */
@RunWith(RobolectricTestRunner::class)
class FeatureEntryContractTest {
    @get:Rule
    val compose = createComposeRule()

    private val moduleId = requireNotNull(System.getProperty("gatuno.feature.id"))

    private val registry =
        FeatureRegistry(ServiceLoader.load(FeatureEntry::class.java, javaClass.classLoader))

    @Test
    fun the_module_registers_exactly_one_entry_named_after_its_directory() {
        assertEquals(listOf(moduleId), registry.ids)
    }

    @Test
    fun every_settings_row_points_at_a_route() {
        val entry = registry.entries.single()
        assertEquals(listOf(entry.id), entry.settingsRows.map { it.route })
    }

    @Test
    fun the_route_renders_its_title() {
        val row = registry.settingsRows.single()
        compose.setContentWithNavHost(row.route) { navController ->
            registry.registerRoutes(this, navController)
        }
        compose.onNodeWithText(stringRes(row.titleRes)).assertExists()
    }

    @Test
    fun wiping_a_stub_succeeds() {
        val result = registry.wipeAll()
        assertTrue(result.exceptionOrNull()?.toString(), result.isSuccess)
    }
}
