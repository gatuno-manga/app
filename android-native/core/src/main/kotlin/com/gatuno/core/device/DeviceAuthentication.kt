package com.gatuno.core.device

import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import com.gatuno.core.ffi.CanAuthenticate

/** Reads what the device can authenticate with, the value Rust watches as "device can authenticate". */
object DeviceAuthentication {
    /** Biometric enrolled, else the screen lock alone, else nothing. */
    fun read(context: Context): CanAuthenticate {
        val manager = context.getSystemService(BiometricManager::class.java)
        return when {
            manager.canAuthenticate(Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS ->
                CanAuthenticate.BIOMETRIC_ENROLLED
            manager.canAuthenticate(Authenticators.DEVICE_CREDENTIAL) == BiometricManager.BIOMETRIC_SUCCESS ->
                CanAuthenticate.DEVICE_CREDENTIAL_ONLY
            else -> CanAuthenticate.NOTHING
        }
    }
}
