package com.gatuno.features.applock

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The app-lock feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It owns the
 * app lock page of the settings, which has no guard (`LOCK-R2`, `SET-R3`).
 */
class AppLockFeature : FeatureEntry {
    override val id: String = "app-lock"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            Destination.AppLock -> ({ context -> AppLockSettingsPage(context) })
            else -> null
        }
}
