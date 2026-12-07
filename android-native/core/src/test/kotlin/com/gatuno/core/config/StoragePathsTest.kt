package com.gatuno.core.config

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class StoragePathsTest {
    private val paths = StoragePaths.under(File("/data/user/0/com.gatuno.app/no_backup"))

    @Test
    fun everyPathIsUnderTheGatunoDirectoryOfTheRoot() {
        val prefix = "/data/user/0/com.gatuno.app/no_backup/gatuno/"
        val all =
            paths.wipedRoots.flatMap { it.toList() } + paths.bootstrapDir.value + paths.settingsFile.value
        all.forEach { assertTrue("$it is outside $prefix", it.startsWith(prefix)) }
    }

    @Test
    fun everyWipedRootAndItsTrashShareAParent() {
        assertEquals(5, paths.wipedRoots.size)
        paths.wipedRoots.forEach { (root, trash) ->
            assertEquals(File(root).parent, File(trash).parent)
            assertNotEquals(root, trash)
        }
    }

    @Test
    fun theWipedRootsAndTheirTrashesAreDistinct() {
        val all = paths.wipedRoots.flatMap { it.toList() }
        assertEquals(all.size, all.toSet().size)
    }

    @Test
    fun theBootstrapDirectoryAndTheSettingsFileAreOutsideEveryWipedRoot() {
        val kept = listOf(paths.bootstrapDir.value, paths.settingsFile.value)
        val wiped = paths.wipedRoots.flatMap { it.toList() }
        kept.forEach { keptPath ->
            wiped.forEach { wipedPath ->
                assertFalse("$keptPath is inside $wipedPath", isInside(keptPath, wipedPath))
                assertFalse("$wipedPath is inside $keptPath", isInside(wipedPath, keptPath))
            }
        }
    }

    private fun isInside(
        path: String,
        directory: String,
    ): Boolean = File(path).toPath().startsWith(File(directory).toPath())
}
