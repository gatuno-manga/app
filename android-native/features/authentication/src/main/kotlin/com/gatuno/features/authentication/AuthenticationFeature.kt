package com.gatuno.features.authentication

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The authentication feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class AuthenticationFeature :
    FeatureEntry by PlaceholderFeature(
        id = "authentication",
        titleRes = R.string.authentication_auth_sign_in_title,
    )
