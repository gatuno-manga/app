package com.gatuno.features.applock

import androidx.compose.runtime.Composable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen
import com.gatuno.featureapi.slot.FeatureSlot

/**
 * The app-lock feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * app lock page of the settings, which has no guard (`LOCK-R2`, `SET-R3`), and fills the slot of the
 * lock cover.
 */
class AppLockFeature : FeatureEntry {
    override val id: String = "app-lock"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.AppLock -> ({ context -> AppLockSettingsPage(context) })
            else -> null
        }

    override fun slot(slot: FeatureSlot): (@Composable (Core) -> Unit)? =
        when (slot) {
            FeatureSlot.LockCover -> { core -> LockCover(core) }
        }
}
