package com.gatuno.features.authentication

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The authentication feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It
 * owns the sign-in, sign-up and MFA challenge destinations (`AUTH-R1` to `AUTH-R3`), each with its
 * return target as its one input, and the MFA page of the settings (`SET-C11`).
 */
class AuthenticationFeature : FeatureEntry {
    override val id: String = "authentication"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            is Destination.SignIn -> ({ context -> SignInScreen(context, destination.returnTo) })
            is Destination.SignUp -> ({ context -> SignUpScreen(context, destination.returnTo) })
            is Destination.MfaChallenge -> ({ context -> MfaChallengeScreen(context, destination.returnTo) })
            Destination.MfaSettings -> ({ context -> MfaSettingsScreen(context) })
            else -> null
        }
}
