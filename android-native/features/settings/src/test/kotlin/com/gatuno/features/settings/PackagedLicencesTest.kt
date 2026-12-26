package com.gatuno.features.settings

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The file in the package, as `tool/licences.py` wrote it. */
@RunWith(RobolectricTestRunner::class)
class PackagedLicencesTest {
    private val licences =
        runBlocking { PackagedLicences(ApplicationProvider.getApplicationContext<Context>().resources).read().entries }

    private fun named(name: String) = licences.single { it.name == name }

    @Test
    fun `every entry has a licence and its whole text`() {
        for (licence in licences) {
            assertTrue(licence.name, licence.licence.isNotBlank() && licence.texts.isNotEmpty())
            assertTrue(licence.name, licence.texts.all { it.length > 100 })
        }
    }

    @Test
    fun `both stacks and the fonts and icons are there, in the order of the page`() {
        assertEquals(LicenceGroup.entries, licences.map(Licence::group).distinct())
        for (name in listOf(
            "Lucide",
            "Manrope",
            "org.jetbrains.kotlin:kotlin-stdlib",
            "tokio",
            "Rust standard library",
        )) {
            named(name)
        }
        assertEquals(LicenceGroup.Rust, named("rusqlite").group)
    }

    @Test
    fun `a crate shows its own authors and a shared licence its terms`() {
        assertTrue("Tokio Contributors" in named("tokio").texts.single())
        assertTrue("TERMS AND CONDITIONS" in named("androidx.core:core").texts.single())
        assertEquals("Apache-2.0 AND ISC", named("ring").licence)
        assertTrue(named("ring").texts.size > 1)
    }
}
