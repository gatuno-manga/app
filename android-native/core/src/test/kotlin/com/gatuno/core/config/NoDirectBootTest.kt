package com.gatuno.core.config

import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Direct boot would put storage under device-protected rules; no component may opt in. */
class NoDirectBootTest {
    private fun androidNative(): File =
        generateSequence(File("").absoluteFile) { it.parentFile }
            .first { File(it, "settings.gradle.kts").isFile }

    @Test
    fun noSourceManifestDeclaresDirectBootAware() {
        val manifests =
            androidNative()
                .walkTopDown()
                .onEnter { it.name != "build" && it.name != ".gradle" }
                .filter { it.name == "AndroidManifest.xml" }
                .toList()
        assertTrue("no manifest found: the walk is broken", manifests.size >= 2)
        manifests.forEach {
            assertTrue("${it.path} sets directBootAware", !it.readText().contains("directBootAware"))
        }
    }
}
