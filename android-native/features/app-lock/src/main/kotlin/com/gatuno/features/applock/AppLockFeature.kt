package com.gatuno.features.applock

import androidx.compose.runtime.Composable
import com.gatuno.core.ffi.Core
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature
import com.gatuno.featureapi.slot.FeatureSlot

/**
 * The app-lock feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It fills the
 * slot of the lock cover; the settings page is still a placeholder.
 */
class AppLockFeature :
    FeatureEntry by PlaceholderFeature(
        id = "app-lock",
        titleRes = R.string.app_lock_app_lock_title,
    ) {
    override fun slot(slot: FeatureSlot): (@Composable (Core) -> Unit)? =
        when (slot) {
            FeatureSlot.LockCover -> { core -> LockCover(core) }
        }
}
