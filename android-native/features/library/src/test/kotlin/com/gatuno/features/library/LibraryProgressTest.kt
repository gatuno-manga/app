package com.gatuno.features.library

import androidx.compose.runtime.Composer
import androidx.compose.runtime.CompositionTracer
import androidx.compose.runtime.InternalComposeTracingApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.hasScrollToNodeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performScrollToNode
import com.gatuno.core.ffi.DownloadsContent
import com.gatuno.core.ffi.DownloadsPageState
import com.gatuno.core.ffi.DownloadsStanding
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** What a file that arrives draws in a page of 200 books, and that nothing moves under the finger. */
@RunWith(RobolectricTestRunner::class)
@Config(qualifiers = "w400dp-h2000dp")
class LibraryProgressTest {
    @get:Rule
    val rule = createComposeRule()

    /** 200 books, the first of them with [finished] files of a running chapter. */
    private fun page(finished: Int): DownloadsPageState = loaded(many(finished).copy(now = running(finished)))

    private fun many(finished: Int): DownloadsContent {
        val bytes = 100_000_000uL + finished.toULong() * 1_000_000uL
        val first = book(1, DownloadsStanding.Downloading(3u)).copy(bytes = bytes)
        return content(first, *others(DownloadsStanding.Settled))
    }

    private fun others(standing: DownloadsStanding) = Array(199) { book(it + 2, standing) }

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
    fun `files that arrive draw the row of their book and no other, and neither the page`() {
        val fixture = LibraryFixture(page(0))
        fixture.show(rule)
        rule.onNodeWithText("Book 12").assertIsDisplayed()

        val files =
            composed {
                repeat(10) { file ->
                    rule.runOnIdle { fixture.state = page(file + 1) }
                    rule.waitForIdle()
                }
            }

        assertEquals(10, files.count { it == "NowCard" })
        assertEquals(10, files.count { it == "BookDownloadsRow" })
        assertEquals(emptyList<String>(), files.filter { it in listOf("LibraryPage", "Body", "LibraryList") })
        // The tracer sees the rows when they do run.
        val all =
            composed {
                rule.runOnIdle {
                    fixture.state =
                        loaded(content(*(1..200).map { book(it, DownloadsStanding.Paused(1u)) }.toTypedArray()))
                }
            }
        assertTrue("$all", all.count { it == "BookDownloadsRow" } > 10)
    }

    @Test
    fun `the row under the finger stays when a card comes or goes over the list`() {
        val fixture = LibraryFixture(page(1))
        fixture.show(rule)
        rule.onNode(hasScrollToNodeAction()).performScrollToNode(hasText("Book 120"))
        val before = rule.onNodeWithText("Book 120").fetchSemanticsNode().boundsInRoot

        rule.runOnIdle { fixture.state = loaded(many(2)) }
        rule.waitForIdle()

        assertEquals(before, rule.onNodeWithText("Book 120").fetchSemanticsNode().boundsInRoot)
    }
}
