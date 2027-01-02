package com.gatuno.features.bookdetails

import androidx.compose.runtime.Composer
import androidx.compose.runtime.CompositionTracer
import androidx.compose.runtime.InternalComposeTracingApi
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.performScrollToNode
import com.gatuno.core.ffi.BookDetailsDownload
import com.gatuno.core.ffi.BookDetailsReading
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.util.Locale

/** What a download changes, and what it leaves alone. */
@RunWith(RobolectricTestRunner::class)
class ChapterDownloadsTest {
    @get:Rule
    val rule = createComposeRule()

    private fun running(finished: Int) = BookDetailsDownload.Running(finished.toUInt(), planned = 1200u)

    /** A long book whose first chapter has [finished] files. */
    private fun book(
        finished: Int,
        reading: BookDetailsReading = BookDetailsReading.UNREAD,
    ) = loaded(
        details((1..1200).map { if (it == 1) chapter(1, reading).with(running(finished)) else chapter(it) }),
    )

    @Test
    fun `a file that arrives leaves the state as it was, the same object`() {
        val before = null.then(book(1))
        val after = before.then(book(2))

        assertSame(before.state, after.state)
        assertEquals(running(2), after.downloads.chapters[chapterId(1)]?.state)
        assertNotSame(after.state, after.then(book(2, BookDetailsReading.READ)).state)
    }

    /** The composables that run while [change] is drawn, by the name of their function. */
    @OptIn(InternalComposeTracingApi::class)
    private fun composed(change: () -> Unit): List<String> {
        val names = mutableListOf<String>()
        val tracer =
            object : CompositionTracer {
                override fun isTraceInProgress() = true

                override fun traceEventEnd() = Unit

                override fun traceEventStart(
                    key: Int,
                    dirty1: Int,
                    dirty2: Int,
                    info: String,
                ) {
                    names += info.substringBefore(" (").substringAfterLast('.')
                }
            }
        Composer.setTracer(tracer)
        change()
        rule.waitForIdle()
        Composer.setTracer(null)
        return names
    }

    @Test
    fun `files that arrive draw the download of one row, and neither the page nor a row`() {
        val fixture = BookDetailsFixture(book(0))
        fixture.show(rule)
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Chapter 2 - Part 2"))

        val files = composed { repeat(20) { rule.runOnIdle { fixture.state = book((it + 1) * 12) } } }

        assertEquals(20, files.count { it == "DownloadWords" })
        assertEquals(20, files.count { it == "DownloadIndicator" })
        val rest = listOf("BookDetailsPage", "BookBody", "Chapter", "ChapterRow", "MarkLine", "TitleLine")
        assertEquals(emptyList<String>(), files.filter { it in rest })

        val read = composed { fixture.state = book(240, BookDetailsReading.READ) }
        // The tracer sees them when they do run.
        assertTrue("$read", read.containsAll(listOf("BookDetailsPage", "ChapterRow", "MarkLine")))
    }

    @Test
    fun `the percent is whole, and 0 until the files are known`() {
        assertEquals(0, BookDetailsDownload.Running(0u, 0u).percent)
        assertEquals(39, BookDetailsDownload.Running(399u, 1000u).percent)
        assertEquals(100, BookDetailsDownload.Running(UInt.MAX_VALUE, UInt.MAX_VALUE).percent)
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
