package com.gatuno.app

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gatuno.core.ffi.Core
import com.gatuno.featureapi.FeatureRegistry
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

/** The Rust registrar and the Kotlin ServiceLoader describe the same 13 features. */
@RunWith(AndroidJUnit4::class)
class FeatureParityTest {
    @Test
    fun rust_and_kotlin_register_the_same_features() {
        assertEquals(Core().features().sorted(), FeatureRegistry.load().ids)
    }
}
