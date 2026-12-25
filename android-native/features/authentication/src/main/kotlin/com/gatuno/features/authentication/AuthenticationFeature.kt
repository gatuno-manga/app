package com.gatuno.features.authentication

import com.gatuno.core.ffi.Destination
import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.FeatureScreen

/**
 * The authentication feature's entry, discovered by `ServiceLoader` (see `META-INF/services`). It
 * owns the sign-in and sign-up destinations (`AUTH-R1`, `AUTH-R2`); each has its return target as
 * its input. The MFA challenge and the MFA settings page are #412.
 */
class AuthenticationFeature : FeatureEntry {
    override val id: String = "authentication"

    override fun screen(destination: Destination): FeatureScreen? =
        when (destination) {
            is Destination.SignIn -> ({ context -> SignInScreen(context, destination.returnTo) })
            is Destination.SignUp -> ({ context -> SignUpScreen(context, destination.returnTo) })
            else -> null
        }
}
