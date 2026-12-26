package com.gatuno.featureapi

import androidx.compose.runtime.Composable
import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.slot.FeatureSlot

/**
 * What a feature module contributes to the app: the screens for app-crate destinations and,
 * optionally, the composable of a slot. Implement it as a public class with a no-argument
 * constructor and list it in `META-INF/services/com.gatuno.featureapi.FeatureEntry` inside the
 * module: [FeatureRegistry] finds it with `ServiceLoader`, so the app never names it.
 *
 * [id] is the module's directory name (lowercase kebab-case). Both functions answer `null` by
 * default, so a module with no screen yet implements [id] only and a new destination variant
 * breaks no module.
 */
interface FeatureEntry {
    val id: String

    /** The screen for [destination], or `null` when this module does not own it. */
    fun screen(destination: Destination): FeatureScreen? = null

    /**
     * The composable that fills [slot], or `null` when this module does not fill it. The host gives it
     * the `Core`, as it gives a screen its context.
     */
    fun slot(slot: FeatureSlot): (@Composable (Core) -> Unit)? = null
}
