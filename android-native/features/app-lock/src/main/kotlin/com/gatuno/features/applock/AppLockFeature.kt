package com.gatuno.features.applock

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The app-lock feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class AppLockFeature :
    FeatureEntry by PlaceholderFeature(
        id = "app-lock",
        titleRes = R.string.app_lock_app_lock_title,
    )
