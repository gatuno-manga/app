package com.gatuno.features.applock

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.slot.FeatureSlot
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

class AppLockFeatureTest {
    private val feature = AppLockFeature()

    /** Without its cover a locked app shows a blank screen, and without its page no lock can be set. */
    @Test
    fun `it gives both the lock cover and the settings page`() {
        assertNotNull(feature.slot(FeatureSlot.LockCover))
        assertNotNull(feature.screen(Destination.AppLock))
        assertNull(feature.screen(Destination.Home))
    }
}
