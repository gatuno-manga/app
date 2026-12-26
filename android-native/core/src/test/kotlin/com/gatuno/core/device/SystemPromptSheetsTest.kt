package com.gatuno.core.device

import android.app.Application
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.shadows.ShadowBiometricPrompt

/**
 * What the sheet asks the system for and what becomes of its answers, over the platform
 * Robolectric fakes. That the sheet of a real device shows is `HeadlessStartInstrumentedTest`.
 */
@RunWith(RobolectricTestRunner::class)
class SystemPromptSheetsTest {
    private val sheets = SystemPromptSheets(ApplicationProvider.getApplicationContext<Application>())
    private val ends = mutableListOf<PromptOutcome>()

    private fun open(fallback: CredentialFallback): OpenSheet = sheets.open(fallback) { ends += it }

    private fun endThePass() = shadowOf(Looper.getMainLooper()).idle()

    @Test
    fun aBiometricOnlySheetDoesNotAskForTheScreenLock() {
        open(CredentialFallback.DENIED)
        assertEquals(Authenticators.BIOMETRIC_STRONG, ShadowBiometricPrompt.getCurrentPrompt()?.allowedAuthenticators)
    }

    @Test
    fun aSheetWithTheFallbackAsksForBoth() {
        open(CredentialFallback.ALLOWED)
        assertEquals(
            Authenticators.BIOMETRIC_STRONG or Authenticators.DEVICE_CREDENTIAL,
            ShadowBiometricPrompt.getCurrentPrompt()?.allowedAuthenticators,
        )
    }

    @Test
    fun aWrongFingerDoesNotEndTheSheetAndAnAuthenticationIsASuccess() {
        open(CredentialFallback.ALLOWED)
        ShadowBiometricPrompt.failCurrentSessionOnce()
        endThePass()
        assertEquals(emptyList<PromptOutcome>(), ends)

        ShadowBiometricPrompt.authenticateCurrentSessionSuccessfully()
        endThePass()
        assertEquals(listOf(PromptOutcome.SUCCESS), ends)
    }

    @Test
    fun anErrorOfTheSystemEndsTheSheetWithItsOutcome() {
        open(CredentialFallback.DENIED)
        ShadowBiometricPrompt.authenticateCurrentSessionWithError(BiometricPrompt.BIOMETRIC_ERROR_LOCKOUT, "text")
        endThePass()
        assertEquals(listOf(PromptOutcome.LOCKED_OUT), ends)
    }

    @Test
    fun aDismissedSheetIsTakenAwayAndIsNoSuccess() {
        val sheet = open(CredentialFallback.ALLOWED)
        assertNotNull(ShadowBiometricPrompt.getCurrentPrompt())
        sheet.dismiss()
        endThePass()
        assertNull(ShadowBiometricPrompt.getCurrentPrompt())
        assertEquals(emptyList<PromptOutcome>(), ends - PromptOutcome.CANCELLED)
    }
}
