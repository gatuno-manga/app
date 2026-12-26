package com.gatuno.core.device

import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome

/**
 * What the codes of the system mean to the prompt port. Nothing here answers
 * [PromptOutcome.SUCCESS] but [ofSuccess], which only `onAuthenticationSucceeded` calls.
 */
internal object PromptOutcomes {
    /** `BIOMETRIC_ERROR_NEGATIVE_BUTTON`: the system has the code and its SDK hides it. */
    const val NEGATIVE_BUTTON = 13

    /** The authenticators a prompt accepts: strong biometrics, and the screen lock when it is allowed. */
    fun authenticators(fallback: CredentialFallback): Int =
        when (fallback) {
            CredentialFallback.ALLOWED -> Authenticators.BIOMETRIC_STRONG or Authenticators.DEVICE_CREDENTIAL
            CredentialFallback.DENIED -> Authenticators.BIOMETRIC_STRONG
        }

    /**
     * Why no prompt can show, from a code of `BiometricManager.canAuthenticate`, or null when one
     * can. A code this app does not know counts as [PromptOutcome.UNAVAILABLE]: the prompt cannot
     * run, and the app must be able to say so.
     */
    fun ofCheck(code: Int): PromptOutcome? =
        when (code) {
            BiometricManager.BIOMETRIC_SUCCESS -> null
            BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED -> PromptOutcome.NO_BIOMETRICS_ENROLLED
            BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE -> PromptOutcome.NO_SENSOR
            BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT,
            BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT,
            -> PromptOutcome.LOCKED_OUT
            else -> PromptOutcome.UNAVAILABLE
        }

    /** How a prompt ended, from the code of `onAuthenticationError`; an unknown one is a failure. */
    fun ofError(code: Int): PromptOutcome =
        when (code) {
            BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED,
            BiometricPrompt.BIOMETRIC_ERROR_CANCELED,
            BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT,
            NEGATIVE_BUTTON,
            -> PromptOutcome.CANCELLED
            BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT,
            BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT,
            -> PromptOutcome.LOCKED_OUT
            BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL -> PromptOutcome.NO_SCREEN_LOCK
            BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS -> PromptOutcome.NO_BIOMETRICS_ENROLLED
            BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT -> PromptOutcome.NO_SENSOR
            BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE,
            BiometricPrompt.BIOMETRIC_ERROR_SECURITY_UPDATE_REQUIRED,
            BiometricPrompt.BIOMETRIC_ERROR_IDENTITY_CHECK_NOT_ACTIVE,
            BiometricPrompt.BIOMETRIC_ERROR_NOT_ENABLED_FOR_APPS,
            -> PromptOutcome.UNAVAILABLE
            else -> PromptOutcome.FAILED
        }

    /**
     * How a prompt that authenticated ended, from the type of its result. The system does not offer
     * the screen lock in a biometric-only prompt; if a device ever took it there, it is a failure.
     */
    fun ofSuccess(
        type: Int,
        fallback: CredentialFallback,
    ): PromptOutcome =
        when {
            type == BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC -> PromptOutcome.SUCCESS
            fallback == CredentialFallback.ALLOWED -> PromptOutcome.SUCCESS
            else -> PromptOutcome.FAILED
        }
}
