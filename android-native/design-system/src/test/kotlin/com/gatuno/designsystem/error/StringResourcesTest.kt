package com.gatuno.designsystem.error

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The conversion's invariants: one name per module and language, and the two languages match. */
class StringResourcesTest {
    private val root = File("..").canonicalFile

    private fun resDirs(): List<File> =
        listOf(File(root, "app"), File(root, "design-system"))
            .plus(File(root, "features").listFiles().orEmpty())
            .map { File(it, "src/main/res") }
            .filter { it.isDirectory }

    private fun names(dir: File): List<String> =
        dir
            .listFiles { f -> f.name.endsWith("strings.xml") || f.name.endsWith("_strings.xml") }
            .orEmpty()
            .flatMap { f ->
                Regex("""<(?:string|plurals) name="([^"]+)"""").findAll(f.readText()).map { it.groupValues[1] }.toList()
            }

    @Test
    fun every_module_has_the_same_names_in_both_languages() {
        for (res in resDirs()) {
            assertEquals(res.path, names(File(res, "values")).sorted(), names(File(res, "values-pt")).sorted())
        }
    }

    @Test
    fun no_name_is_defined_twice_across_modules_or_files() {
        val all = resDirs().flatMap { names(File(it, "values")) }
        assertEquals(
            all
                .groupBy { it }
                .filter { it.value.size > 1 }
                .keys
                .toString(),
            all.size,
            all.toSet().size,
        )
        assertTrue(all.size > 400)
    }
}
