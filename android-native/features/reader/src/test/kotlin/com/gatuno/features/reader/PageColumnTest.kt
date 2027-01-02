package com.gatuno.features.reader

import com.gatuno.designsystem.image.PageSize
import com.gatuno.designsystem.image.TileCut
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** How a page is cut for decoding, and where things are in a column of pages. */
class PageColumnTest {
    private companion object {
        const val COLUMN = 1080
        const val TEXTURE = 4096
    }

    private fun rows(
        width: Int,
        height: Int,
    ) = rowsOf(PageSize(width, height, tileable = true), COLUMN)

    @Test
    fun a_page_of_a_common_size_is_decoded_whole_at_its_own_size() {
        val rows = rows(1200, 1800).single()

        assertEquals(TileCut.Whole, rows.cut)
        assertEquals(1, rows.sample)
    }

    @Test
    fun a_tall_page_is_cut_into_parts_that_cover_it_once() {
        val rows = rows(800, 15_000)

        assertEquals(8, rows.size)
        assertEquals((0 until 15_000).toList(), rows.flatMap { it.lines.toList() })
        assertTrue(rows.all { it.cut == TileCut.Part && it.sample == 1 && it.lines.count() <= 2048 })
    }

    @Test
    fun no_picture_is_larger_than_a_texture_or_has_an_empty_side() {
        val sizes = listOf(800 to 15_000, 10_000 to 1_000, 9_000 to 90_000, 1_000 to 4_000, 1_600 to 8_193, 20_000 to 3)
        val all = sizes.flatMap { (width, height) -> listOf(true, false).map { PageSize(width, height, it) } }

        all
            .flatMap { size -> rowsOf(size, COLUMN).map { decodedSize(size, it, COLUMN) } }
            .forEach {
                assertTrue(it.width in 1..TEXTURE)
                assertTrue(it.height in 1..TEXTURE)
            }
    }

    @Test
    fun a_picture_is_held_no_wider_than_200_percent_shows() {
        val size = PageSize(4_000, 6_000, tileable = true)
        val pictures = rowsOf(size, COLUMN).map { decodedSize(size, it, COLUMN) }

        assertTrue(pictures.all { it.width == 2 * COLUMN })
        // 3240 rows in all, not the 6000 of the file: 28 MB and not 96.
        assertTrue(pictures.sumOf { it.height } in 3238..3240)
    }

    @Test
    fun a_huge_page_is_sampled_down_to_what_a_double_tap_needs() {
        assertEquals(2, rows(4_400, 6_000).first().sample)
    }

    @Test
    fun parts_are_placed_without_a_gap() {
        val column = PageColumn(listOf(PageShape(PageRatio(800, 15_000), rows(800, 15_000))), 1081, 800)

        column.parts.zipWithNext().forEach { (one, next) -> assertEquals(one.top + one.height, next.top) }
        assertEquals(column.total, column.parts.sumOf { it.height })
    }

    @Test
    fun a_position_is_the_part_and_how_far_into_it() {
        val column = PageColumn(List(3) { PageShape(PageRatio(1, 2)) }, 100, 150)

        assertEquals(1 to 50, column.position(250))
        assertEquals(250, column.scrollOf(1, 50))
        assertEquals(1, column.pageAt(200))
        assertEquals(0, column.pageAt(199))
    }

    @Test
    fun the_current_page_is_the_one_across_the_middle_and_the_last_one_at_the_end() {
        val column = PageColumn(listOf(1000, 1000, 100).map { PageShape(PageRatio(100, it)) }, 100, 800)

        assertEquals(0, column.currentPage(599))
        assertEquals(1, column.currentPage(600))
        assertEquals(2, column.currentPage(column.maxScroll))
    }
}
