package com.gatuno.features.certificates

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

/**
 * The certificates feature's entry, discovered by `ServiceLoader` (see `META-INF/services`).
 * A placeholder until the feature is built.
 */
class CertificatesFeature :
    FeatureEntry by PlaceholderFeature(
        id = "certificates",
        titleRes = R.string.certificates_title,
    )
