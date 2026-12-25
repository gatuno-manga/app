package com.gatuno.features.authentication

import androidx.compose.ui.test.junit4.v2.createComposeRule
import com.gatuno.core.ffi.ErrorCode
import com.gatuno.core.ffi.SignInFailure
import com.gatuno.designsystem.components.molecules.FormMessageKind
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Every failure has its own text, in both languages (`AUTH-C5`, `AUTH-G3`). */
@RunWith(RobolectricTestRunner::class)
class AuthMessagesTest {
    @get:Rule
    val rule = createComposeRule()

    private val failures =
        listOf(
            SignInFailure.InvalidCredentials,
            SignInFailure.RateLimited(null),
            SignInFailure.RateLimited(3600uL),
            SignInFailure.Rejected,
            SignInFailure.Offline,
            SignInFailure.NoAnswer,
            SignInFailure.Unexpected,
            SignInFailure.NotStored,
            SignInFailure.Superseded,
            SignInFailure.Failed(ErrorCode.ServerException()),
            SignInFailure.Failed(ErrorCode.Transient()),
            SignInFailure.Failed(ErrorCode.Tls()),
            SignInFailure.Failed(ErrorCode.NoServer()),
        )

    private fun texts(vararg asked: SignInFailure): List<String> {
        val texts = mutableListOf<String>()
        rule.setContent {
            texts.clear()
            asked.forEach { texts += failureMessage(it) }
        }
        rule.waitForIdle()
        return texts
    }

    @Test
    fun `no two failures share a text`() {
        assertEquals(failures.size, texts(*failures.toTypedArray()).toSet().size)
    }

    @Test
    @Config(qualifiers = "pt")
    fun `no two failures share a text in Portuguese`() {
        val texts = texts(*failures.toTypedArray())

        assertEquals(failures.size, texts.toSet().size)
        assertEquals("Email ou senha incorretos.", texts.first())
        assertEquals("Muitas tentativas. Aguarde 60 minutos e tente novamente.", texts[2])
    }

    @Test
    fun `the wait is in whole minutes, rounded up`() {
        val texts =
            texts(
                SignInFailure.RateLimited(1uL),
                SignInFailure.RateLimited(60uL),
                SignInFailure.RateLimited(61uL),
            )

        val oneMinute = stringRes(R.string.authentication_form_error_rate_limited)
        val two = stringRes(R.string.authentication_form_error_rate_limited_minutes).format(2)
        assertEquals(listOf(oneMinute, oneMinute, two), texts)
        assertNotEquals(oneMinute, two)
    }

    @Test
    fun `offline has one text and the icon of an unreachable server, however it is told`() {
        val shared = SignInFailure.Failed(ErrorCode.Offline())
        val texts = texts(SignInFailure.Offline, shared)

        assertEquals(1, texts.toSet().size)
        assertEquals(FormMessageKind.Unreachable, SignInFailure.Offline.messageKind())
        assertEquals(FormMessageKind.Unreachable, shared.messageKind())
        assertEquals(FormMessageKind.Error, SignInFailure.InvalidCredentials.messageKind())
        // The server was reached: a timeout does not tell the user to check the connection.
        assertEquals(FormMessageKind.Error, SignInFailure.NoAnswer.messageKind())
    }
}
