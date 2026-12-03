package com.gatuno.features.users

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The users feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class UsersFeature :
    FeatureEntry by PlaceholderFeature(
        id = "users",
        titleRes = R.string.users_title,
    )
