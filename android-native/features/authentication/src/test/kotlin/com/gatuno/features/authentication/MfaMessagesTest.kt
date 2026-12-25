package com.gatuno.features.authentication

import androidx.compose.ui.test.junit4.v2.createComposeRule
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.MfaSettingsFailure
import com.gatuno.core.ffi.MfaSettingsPhase
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** No text of the MFA screens speaks of the email and the password, or offers a used code again. */
@RunWith(RobolectricTestRunner::class)
class MfaMessagesTest {
    @get:Rule
    val rule = createComposeRule()

    private val failures =
        listOf(
            SignInFailure.InvalidCredentials,
            SignInFailure.RateLimited(null),
            SignInFailure.Rejected,
            SignInFailure.Offline,
            SignInFailure.NoAnswer,
            SignInFailure.Unexpected,
            SignInFailure.NotStored,
            SignInFailure.Superseded,
            SignInFailure.Failed(ErrorCode.ServerException()),
            SignInFailure.Failed(ErrorCode.Unauthorized()),
        )

    private var challenge = emptyList<String>()
    private var setup = emptyList<String>()
    private var status = emptyList<String>()

    private fun read() {
        rule.setContent {
            challenge = failures.map { codeFailureMessage(it) }
            setup = failures.map { settingsFailureMessage(MfaSettingsFailure.Other(it), MfaSettingsPhase.Setup) }
            status = failures.map { settingsFailureMessage(MfaSettingsFailure.Other(it), MfaSettingsPhase.Disabled) }
        }
        rule.waitForIdle()
    }

    @Test
    fun `no text is about the sign-in form`() {
        read()

        (challenge + setup + status).forEach { assertFalse(it, it.contains("password", ignoreCase = true)) }
    }

    @Test
    @Config(qualifiers = "pt")
    fun `no text is about the sign-in form in Portuguese`() {
        read()

        (challenge + setup + status).forEach { assertFalse(it, it.contains("senha", ignoreCase = true)) }
    }

    @Test
    fun `an answer that may have turned the factor on says so in the set-up only`() {
        read()

        val doubt = stringRes(R.string.authentication_mfa_setup_in_doubt)
        val inDoubt = failures.filterIndexed { index, _ -> setup[index] == doubt }
        assertEquals(
            listOf(SignInFailure.NoAnswer, SignInFailure.Unexpected, failures[8]),
            inDoubt,
        )
        assertFalse(doubt in status + challenge)
    }

    @Test
    fun `an access token that was renewed since asks for another try, not for a sign-in`() {
        read()

        val retry = stringRes(R.string.authentication_mfa_error_unknown)
        assertEquals(listOf(retry, retry), listOf(setup.last(), status.last()))
    }
}
