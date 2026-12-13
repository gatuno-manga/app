package com.gatuno.features.profile

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The profile feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class ProfileFeature :
    FeatureEntry by PlaceholderFeature(
        id = "profile",
        titleRes = R.string.profile_user_me_title,
    )
