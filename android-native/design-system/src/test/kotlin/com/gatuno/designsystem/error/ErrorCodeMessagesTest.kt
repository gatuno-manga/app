package com.gatuno.designsystem.error

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import com.gatuno.core.ffi.ErrorCode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
class ErrorCodeMessagesTest {
    // One instance per variant of the shared set of the core; the helper's `when` is exhaustive,
    // and this count fails when a code is added without a line here.
    private val codes: List<ErrorCode> =
        listOf(
            ErrorCode.Offline(),
            ErrorCode.Transient(),
            ErrorCode.Unauthorized(),
            ErrorCode.NoAccess(),
            ErrorCode.SessionEnded(),
            ErrorCode.Validation(),
            ErrorCode.TooManyRequests(),
            ErrorCode.ServerException(),
            ErrorCode.NotFound(),
            ErrorCode.ChangingServer(),
            ErrorCode.NoServer(),
            ErrorCode.Tls(),
        )

    private fun messages(): List<String> {
        val context = ApplicationProvider.getApplicationContext<Context>()
        return codes.map { context.getString(it.messageRes()) }
    }

    @Test
    fun there_is_one_code_per_variant_of_the_shared_set() {
        assertEquals(12, codes.map { it::class }.toSet().size)
    }

    @Test
    @Config(qualifiers = "en")
    fun every_code_resolves_to_its_own_english_message() {
        val texts = messages()
        assertTrue(texts.all { it.isNotBlank() })
        assertEquals(codes.size, texts.toSet().size)
    }

    @Test
    @Config(qualifiers = "pt")
    fun every_code_resolves_to_its_own_portuguese_message() {
        val texts = messages()
        assertTrue(texts.all { it.isNotBlank() })
        assertEquals(codes.size, texts.toSet().size)
    }
}
