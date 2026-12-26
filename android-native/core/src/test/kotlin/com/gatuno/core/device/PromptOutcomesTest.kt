package com.gatuno.core.device

import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Test

class PromptOutcomesTest {
    @Test
    fun eachErrorOfThePromptHasOneOutcome() {
        assertEquals(ERRORS, ERRORS.keys.associateWith(PromptOutcomes::ofError))
        // The table names every error the SDK this app compiles against has.
        val ofTheSdk =
            BiometricPrompt::class.java.fields
                .filter { it.name.startsWith("BIOMETRIC_ERROR_") }
                .map { it.getInt(null) }
        assertEquals(emptyList<Int>(), ofTheSdk - ERRORS.keys)
    }

    @Test
    fun noErrorCodeKnownOrNotIsASuccess() {
        for (code in -1..CODES) assertNotEquals("$code", PromptOutcome.SUCCESS, PromptOutcomes.ofError(code))
        assertEquals(PromptOutcome.FAILED, PromptOutcomes.ofError(CODES))
    }

    @Test
    fun eachAnswerOfTheCheckIsCanOrTheReasonWhyNot() {
        val table =
            mapOf(
                BiometricManager.BIOMETRIC_SUCCESS to null,
                BiometricManager.BIOMETRIC_ERROR_HW_UNAVAILABLE to PromptOutcome.UNAVAILABLE,
                BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT to PromptOutcome.LOCKED_OUT,
                BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT to PromptOutcome.LOCKED_OUT,
                BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED to PromptOutcome.NO_BIOMETRICS_ENROLLED,
                BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE to PromptOutcome.NO_SENSOR,
                BiometricManager.BIOMETRIC_ERROR_SECURITY_UPDATE_REQUIRED to PromptOutcome.UNAVAILABLE,
                BiometricManager.BIOMETRIC_ERROR_IDENTITY_CHECK_NOT_ACTIVE to PromptOutcome.UNAVAILABLE,
                BiometricManager.BIOMETRIC_ERROR_NOT_ENABLED_FOR_APPS to PromptOutcome.UNAVAILABLE,
                CODES to PromptOutcome.UNAVAILABLE,
            )
        assertEquals(table, table.keys.associateWith(PromptOutcomes::ofCheck))
    }

    @Test
    fun theScreenLockIsAcceptedOnlyWhenItIsAllowed() {
        assertEquals(
            Authenticators.BIOMETRIC_STRONG or Authenticators.DEVICE_CREDENTIAL,
            PromptOutcomes.authenticators(CredentialFallback.ALLOWED),
        )
        assertEquals(Authenticators.BIOMETRIC_STRONG, PromptOutcomes.authenticators(CredentialFallback.DENIED))

        val pin = BiometricPrompt.AUTHENTICATION_RESULT_TYPE_DEVICE_CREDENTIAL
        val finger = BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC
        assertEquals(PromptOutcome.SUCCESS, PromptOutcomes.ofSuccess(pin, CredentialFallback.ALLOWED))
        assertEquals(PromptOutcome.SUCCESS, PromptOutcomes.ofSuccess(finger, CredentialFallback.ALLOWED))
        assertEquals(PromptOutcome.SUCCESS, PromptOutcomes.ofSuccess(finger, CredentialFallback.DENIED))
        assertEquals(PromptOutcome.FAILED, PromptOutcomes.ofSuccess(pin, CredentialFallback.DENIED))
    }

    private companion object {
        /** Above every code the system has. */
        const val CODES = 200

        val ERRORS =
            mapOf(
                BiometricPrompt.BIOMETRIC_ERROR_HW_UNAVAILABLE to PromptOutcome.UNAVAILABLE,
                BiometricPrompt.BIOMETRIC_ERROR_UNABLE_TO_PROCESS to PromptOutcome.FAILED,
                BiometricPrompt.BIOMETRIC_ERROR_TIMEOUT to PromptOutcome.CANCELLED,
                BiometricPrompt.BIOMETRIC_ERROR_NO_SPACE to PromptOutcome.FAILED,
                BiometricPrompt.BIOMETRIC_ERROR_CANCELED to PromptOutcome.CANCELLED,
                BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT to PromptOutcome.LOCKED_OUT,
                BiometricPrompt.BIOMETRIC_ERROR_VENDOR to PromptOutcome.FAILED,
                BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT_PERMANENT to PromptOutcome.LOCKED_OUT,
                BiometricPrompt.BIOMETRIC_ERROR_USER_CANCELED to PromptOutcome.CANCELLED,
                BiometricPrompt.BIOMETRIC_ERROR_NO_BIOMETRICS to PromptOutcome.NO_BIOMETRICS_ENROLLED,
                BiometricPrompt.BIOMETRIC_ERROR_HW_NOT_PRESENT to PromptOutcome.NO_SENSOR,
                PromptOutcomes.NEGATIVE_BUTTON to PromptOutcome.CANCELLED,
                BiometricPrompt.BIOMETRIC_ERROR_NO_DEVICE_CREDENTIAL to PromptOutcome.NO_SCREEN_LOCK,
                BiometricPrompt.BIOMETRIC_ERROR_SECURITY_UPDATE_REQUIRED to PromptOutcome.UNAVAILABLE,
                BiometricPrompt.BIOMETRIC_ERROR_IDENTITY_CHECK_NOT_ACTIVE to PromptOutcome.UNAVAILABLE,
                BiometricPrompt.BIOMETRIC_ERROR_NOT_ENABLED_FOR_APPS to PromptOutcome.UNAVAILABLE,
            )
    }
}
