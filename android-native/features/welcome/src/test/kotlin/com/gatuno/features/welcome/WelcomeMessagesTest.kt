package com.gatuno.features.welcome

import com.gatuno.core.ffi.ErrorCode
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Every failure has its own text, in both languages (`WELC-C6`, `WELC-G1`). */
@RunWith(RobolectricTestRunner::class)
class WelcomeMessagesTest {
    private val failures =
        listOf(
            WelcomeFailure.InvalidUrl,
            WelcomeFailure.Unreachable,
            WelcomeFailure.NotGatunoServer,
            WelcomeFailure.Tls,
            WelcomeFailure.Redirected,
            WelcomeFailure.RedirectedToHttps,
            WelcomeFailure.ServerTooOld,
            WelcomeFailure.AlreadySet,
            WelcomeFailure.CouldNotSave,
            WelcomeFailure.Shared(ErrorCode.Offline()),
        )

    private fun texts() = failures.map { stringRes(it.messageRes()) }

    @Test
    fun `no two failures share a text`() {
        val texts = texts()

        assertEquals(failures.size, texts.toSet().size)
        assertEquals("Could not reach the server. Check the URL and your connection.", texts[1])
    }

    @Test
    @Config(qualifiers = "pt")
    fun `no two failures share a text in Portuguese`() {
        val texts = texts()

        assertEquals(failures.size, texts.toSet().size)
        assertEquals("Não foi possível acessar o servidor. Verifique a URL e a sua conexão.", texts[1])
    }
}
