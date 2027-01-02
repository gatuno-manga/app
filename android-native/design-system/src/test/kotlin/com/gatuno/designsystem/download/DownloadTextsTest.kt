package com.gatuno.designsystem.download

import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.Locale

@RunWith(RobolectricTestRunner::class)
class DownloadTextsTest {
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
