package com.gatuno.features.reader

import androidx.compose.foundation.lazy.LazyListState
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

/** The state of the page list between two looks at it. */
@RunWith(RobolectricTestRunner::class)
class ImageReaderStateTest {
    private fun column(first: Int) =
        PageColumn(listOf(first, 10, 10, 10).map { PageShape(PageRatio(10, it)) }, 100, 100)

    @Test
    fun a_scroll_not_looked_at_yet_is_still_the_users_after_a_new_column() {
        val list = LazyListState()
        val state = ImageReaderState(list, ImageZoom(), Kept(start = 0, reported = 0))
        val view = ReaderView(opening = 0, screen = 100, base = 100)
        state.lay(column(10), view)
        state.observe { _, _ -> false }

        list.requestScrollToItem(2, 0)
        state.lay(column(11), view)

        assertEquals(2, state.observe { _, _ -> false })
    }
}
