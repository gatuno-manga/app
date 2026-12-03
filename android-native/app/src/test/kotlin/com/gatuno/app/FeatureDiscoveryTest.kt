package com.gatuno.app

import com.gatuno.featureapi.FeatureRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File

/** Every directory under `features/` is discovered, and nothing else is. */
class FeatureDiscoveryTest {
    @Test
    fun the_registry_finds_one_entry_per_feature_directory() {
        val directories =
            File("../features")
                .listFiles { dir -> File(dir, "build.gradle.kts").exists() }
                .orEmpty()
                .map { it.name }
                .sorted()
        assertEquals(directories, FeatureRegistry.load().ids)
    }

    @Test
    fun thirteen_features_are_registered() {
        assertEquals(13, FeatureRegistry.load().ids.size)
    }
}
