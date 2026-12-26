package com.gatuno.core.device

import android.app.Application
import android.content.DialogInterface
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricManager.Authenticators
import android.hardware.biometrics.BiometricPrompt
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.R
import com.gatuno.core.ffi.CredentialFallback
import com.gatuno.core.ffi.PromptOutcome
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowBiometricManager
import org.robolectric.shadows.ShadowBiometricPrompt
import org.robolectric.util.ReflectionHelpers

/** Answers the check by what it asks for: the screen lock, strong biometrics, or both. */
@Implements(BiometricManager::class)
class AnsweringBiometricManager : ShadowBiometricManager() {
    @Implementation
    override fun canAuthenticate(authenticators: Int): Int =
        when (authenticators) {
            Authenticators.DEVICE_CREDENTIAL -> codes[0]
            Authenticators.BIOMETRIC_STRONG -> codes[1]
            else -> codes[2]
        }

    companion object {
        @Volatile
        var codes = listOf<Int>()
    }
}

/**
 * What the sheet asks the system for and what becomes of its answers, over the platform
 * Robolectric fakes. That the sheet of a real device shows is `HeadlessStartInstrumentedTest`.
 */
@RunWith(RobolectricTestRunner::class)
class SystemPromptSheetsTest {
    private val context: Application = ApplicationProvider.getApplicationContext()
    private val sheets = SystemPromptSheets(context)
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
        assertEquals(listOf(PromptOutcome.CANCELLED), ends)
    }

    /** The system tells this button to its listener only; Robolectric has no way to press it. */
    @Test
    fun theCancelButtonOfABiometricOnlySheetIsACancel() {
        open(CredentialFallback.DENIED)
        val prompt = requireNotNull(ShadowBiometricPrompt.getCurrentPrompt())
        val button = ReflectionHelpers.getField<Any>(prompt, "mNegativeButtonInfo")
        val listener = ReflectionHelpers.getField<DialogInterface.OnClickListener>(button, "listener")
        assertEquals(context.getString(R.string.device_prompt_cancel), prompt.negativeButtonText)
        listener.onClick(null, DialogInterface.BUTTON_NEGATIVE)
        assertEquals(listOf(PromptOutcome.CANCELLED), ends)
    }

    @Test
    @Config(shadows = [AnsweringBiometricManager::class])
    fun whyNoSheetCanShowIsTheScreenLockFirstAndThenWhatTheSheetAccepts() {
        val ok = BiometricManager.BIOMETRIC_SUCCESS
        val none = BiometricManager.BIOMETRIC_ERROR_NONE_ENROLLED
        val noSensor = BiometricManager.BIOMETRIC_ERROR_NO_HARDWARE
        // The screen lock, strong biometrics alone, both; then why not with the fallback and without.
        val table =
            listOf(
                listOf(none, none, none) to (PromptOutcome.NO_SCREEN_LOCK to PromptOutcome.NO_SCREEN_LOCK),
                listOf(none, noSensor, none) to (PromptOutcome.NO_SCREEN_LOCK to PromptOutcome.NO_SCREEN_LOCK),
                listOf(none, ok, ok) to (PromptOutcome.NO_SCREEN_LOCK to PromptOutcome.NO_SCREEN_LOCK),
                listOf(ok, none, ok) to (null to PromptOutcome.NO_BIOMETRICS_ENROLLED),
                listOf(ok, noSensor, ok) to (null to PromptOutcome.NO_SENSOR),
                listOf(ok, ok, ok) to (null to null),
            )
        for ((codes, wanted) in table) {
            AnsweringBiometricManager.codes = codes
            val seen = sheets.whyNot(CredentialFallback.ALLOWED) to sheets.whyNot(CredentialFallback.DENIED)
            assertEquals("$codes", wanted, seen)
        }
    }
}
