package com.gatuno.features.browse

import com.gatuno.core.ffi.BrowseActiveFilter
import com.gatuno.core.ffi.BrowseBookType
import com.gatuno.core.ffi.BrowseFailure
import com.gatuno.core.ffi.BrowseLoad
import com.gatuno.core.ffi.BrowseMore
import com.gatuno.core.ffi.BrowseOfflineNotice
import com.gatuno.core.ffi.BrowseQuery
import com.gatuno.core.ffi.BrowseState
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Which of two states is drawn: the load, the offline notice and the books come together. */
class BooksBodyTest {
    private fun footer(state: BrowseState) = (bodyOf(state) as BooksBody.Listed).footer

    @Test
    fun `with no book the load and the notice choose the view`() {
        val none = listed(0)
        assertEquals(BooksBody.Loading, bodyOf(none.copy(load = BrowseLoad.Loading)))
        assertEquals(BooksBody.Failed, bodyOf(none.copy(load = BrowseLoad.Failed(Refused))))
        assertEquals(BooksBody.NoBooks, bodyOf(none))
        assertEquals(BooksBody.OnlyHidden, bodyOf(none.copy(load = OnRequest, total = 100u)))
    }

    @Test
    fun `an empty answer to a search or a filter is no match, whatever the total says`() {
        val searched = listed(0).let { it.copy(query = BrowseQuery("akira", it.query.sort), total = 7u) }
        assertEquals(BooksBody.NoMatch, bodyOf(searched))
        assertEquals(BooksBody.NoMatch, bodyOf(listed(0).filtered(BrowseActiveFilter.Type(BrowseBookType.MANGA))))
    }

    @Test
    fun `an offline view stays while its own action runs`() {
        val nothing = listed(0).noticed(BrowseOfflineNotice.NOTHING_SAVED)
        val failed = nothing.copy(load = BrowseLoad.Failed(BrowseFailure.Offline))
        assertEquals(BooksBody.NothingSaved(Waiting.No), bodyOf(failed))
        assertEquals(BooksBody.NothingSaved(Waiting.Yes), bodyOf(nothing.copy(load = BrowseLoad.Loading)))
        val noMatch = listed(0).noticed(BrowseOfflineNotice.NO_MATCH)
        assertEquals(BooksBody.NoSavedMatch(Waiting.No), bodyOf(noMatch))
        assertEquals(BooksBody.NoSavedMatch(Waiting.Yes), bodyOf(noMatch.copy(load = BrowseLoad.Loading)))
    }

    @Test
    fun `the paused note wins over a failure and the next page wins over the note`() {
        val paused = listed(3, Available).noticed(BrowseOfflineNotice.PAGING_PAUSED)
        assertEquals(BooksFooter.Paused, footer(paused))
        assertEquals(BooksFooter.Paused, footer(paused.copy(load = BrowseLoad.AppendFailed(Refused))))
        assertEquals(BooksFooter.Paused, footer(paused.copy(load = BrowseLoad.Failed(Refused))))
        assertEquals(BooksFooter.PausedRefreshing, footer(paused.copy(load = BrowseLoad.Refreshing)))
        assertEquals(BooksFooter.Loading, footer(paused.copy(load = BrowseLoad.LoadingMore)))
    }

    @Test
    fun `the end of the list says what follows`() {
        assertEquals(BooksFooter.Nothing, footer(listed(3)))
        assertEquals(BooksFooter.OnRequest, footer(listed(3, OnRequest)))
        assertEquals(BooksFooter.AppendFailed, footer(listed(3, BrowseLoad.AppendFailed(Refused))))
        assertEquals(BooksFooter.RefreshFailed, footer(listed(3, BrowseLoad.Failed(Refused))))
        assertEquals(BooksFooter.EndOfSaved, footer(listed(3).noticed(BrowseOfflineNotice.END_OF_SAVED_BOOKS)))
    }

    @Test
    fun `a scroll asks for a page only when one is available and paging is not paused`() {
        assertTrue(pagesOnScroll(listed(3, Available)))
        assertTrue(pagesOnScroll(listed(3, Available).noticed(BrowseOfflineNotice.SAVED_BOOKS)))
        assertFalse(pagesOnScroll(listed(3, Available).noticed(BrowseOfflineNotice.PAGING_PAUSED)))
        val others =
            listOf(
                BrowseLoad.Ready(BrowseMore.ON_REQUEST),
                Exhausted,
                BrowseLoad.LoadingMore,
                BrowseLoad.Refreshing,
                BrowseLoad.AppendFailed(Refused),
                BrowseLoad.Failed(Refused),
            )
        assertEquals(emptyList<BrowseLoad>(), others.filter { pagesOnScroll(listed(3, it)) })
    }
}
