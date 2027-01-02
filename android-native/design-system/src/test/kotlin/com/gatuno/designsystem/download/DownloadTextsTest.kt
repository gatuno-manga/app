package com.gatuno.designsystem.download

import com.gatuno.core.ffi.BookDetailsDownloadFailure
import com.gatuno.testing.stringRes
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import java.util.Locale

@RunWith(RobolectricTestRunner::class)
class DownloadTextsTest {
    private fun textIn(
        language: String,
        reason: BookDetailsDownloadFailure,
    ): String {
        RuntimeEnvironment.setQualifiers("+$language")
        return stringRes(reason.message)
    }

    @Test
    fun `every reason has a text of its own in both languages`() {
        val reasons = BookDetailsDownloadFailure.entries
        val texts = listOf("en", "pt").flatMap { language -> reasons.map { textIn(language, it) } }
        assertEquals(texts.toString(), texts.size, texts.distinct().size)
    }

    @Test
    fun `no access says so`() {
        val reason = BookDetailsDownloadFailure.NO_ACCESS
        assertEquals("You don't have access to this chapter.", textIn("en", reason))
        assertEquals("Você não tem acesso a este capítulo.", textIn("pt", reason))
    }

    @Test
    fun `a size is in the units and the numbers of the language`() {
        val brazil = Locale.forLanguageTag("pt-BR")
        assertEquals("34.2 MB", sizeText(34_200_000uL, Locale.US))
        assertEquals("34,2 MB", sizeText(34_200_000uL, brazil).plain())
        assertEquals("3,9 GB", sizeText(3_900_000_000uL, brazil).plain())
        assertEquals("0.5 kB", sizeText(500uL, Locale.US))
        assertEquals("1 MB", sizeText(999_990uL, Locale.US))
    }

    private fun String.plain() = replace('\u00a0', ' ')
}
