package com.gatuno.features.bookdetails

import com.gatuno.core.ffi.BookDetailsFailure
import com.gatuno.core.ffi.BookDetailsPaging
import com.gatuno.core.ffi.BookDetailsPrimary
import com.gatuno.core.ffi.BookDetailsReading
import com.gatuno.core.ffi.Destination
import org.junit.Assert.assertEquals
import org.junit.Test

/** What the page makes of the state, without drawing it. */
class BookDetailsContentsTest {
    private val failed = BookDetailsPaging.Failed(BookDetailsFailure.Offline)

    private fun body(
        chapters: Int,
        paging: BookDetailsPaging,
    ) = chaptersBodyOf(details((1..chapters).map { chapter(it) }, paging))

    @Test
    fun `without chapters only the server can say that there are none`() {
        assertEquals(ChaptersBody.NoChapters, body(0, BookDetailsPaging.End))
        assertEquals(ChaptersBody.NoneSaved, body(0, BookDetailsPaging.Cached))
        assertEquals(ChaptersBody.Failed, body(0, failed))
        assertEquals(ChaptersBody.Loading, body(0, BookDetailsPaging.Loading))
        assertEquals(ChaptersBody.Loading, body(0, BookDetailsPaging.More))
        assertEquals(ChaptersBody.Loading, chaptersBodyOf(null))
    }

    @Test
    fun `a saved list does not end as a whole one does`() {
        assertEquals(ChaptersBody.Listed(ChaptersFooter.Nothing), body(1, BookDetailsPaging.End))
        assertEquals(ChaptersBody.Listed(ChaptersFooter.EndOfSaved), body(1, BookDetailsPaging.Cached))
        assertEquals(ChaptersBody.Listed(ChaptersFooter.Loading), body(1, BookDetailsPaging.LoadingMore))
        assertEquals(ChaptersBody.Listed(ChaptersFooter.Failed), body(1, failed))
    }

    @Test
    fun `the button starts, continues or is not there`() {
        fun read(
            primary: BookDetailsPrimary,
            paging: BookDetailsPaging = BookDetailsPaging.End,
        ) = readActionOf(details(emptyList(), paging, primary))

        assertEquals(
            ReadAction.Read(R.string.book_details_books_start_reading, Destination.Reader(chapterId(1), null)),
            read(BookDetailsPrimary.Start(chapterId(1))),
        )
        assertEquals(
            ReadAction.Read(R.string.book_details_books_continue_reading, Destination.Reader(chapterId(7), null)),
            read(BookDetailsPrimary.Continue(chapterId(7), 11u)),
        )
        assertEquals(ReadAction.None, read(BookDetailsPrimary.Finished))
        assertEquals(ReadAction.None, read(BookDetailsPrimary.Unavailable))
        assertEquals(ReadAction.Pending, read(BookDetailsPrimary.Unavailable, BookDetailsPaging.Loading))
    }

    @Test
    fun `the page a person reads counts from 1 and the reader is given none`() {
        val started = chapter(5, BookDetailsReading.STARTED, openAt = 11)

        assertEquals(ChapterMark.Started(12), started.line().mark)
        assertEquals(Destination.Reader(chapterId(5), null), started.reader())
    }

    @Test
    fun `a chapter between two others keeps its decimals`() {
        assertEquals("10.5", chapter(1).copy(index = 10.5).line().number)
        assertEquals("10", chapter(1).copy(index = 10.0).line().number)
    }
}
