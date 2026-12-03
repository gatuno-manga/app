package com.gatuno.featureapi

import androidx.annotation.StringRes
import androidx.navigation.NavController
import androidx.navigation.NavGraphBuilder

/**
 * What a feature module contributes to the app. Implement it as a public class with a
 * no-argument constructor and list it in `META-INF/services/com.gatuno.featureapi.FeatureEntry`
 * inside the module: [FeatureRegistry] finds it with `ServiceLoader`, so the app never names it.
 *
 * [id] is the module's directory name (lowercase kebab-case) and doubles as the route
 * of the feature's start destination.
 */
interface FeatureEntry {
    val id: String

    /** Rows this feature adds to the settings screen. */
    val settingsRows: List<SettingsRow>

    /** Adds this feature's destinations to the app navigation graph. */
    fun NavGraphBuilder.registerRoutes(navController: NavController)

    /** Deletes what the feature stored for the signed-in account; see [FeatureRegistry.wipeAll]. */
    fun wipe(): Result<Unit>
}

/** A row on the settings screen; [route] is the destination it opens. */
data class SettingsRow(
    val id: String,
    @param:StringRes val titleRes: Int,
    val route: String,
)
