package com.gatuno.features.browse

import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.BrowseLayoutMode
import com.gatuno.core.ffi.BrowseListSort
import com.gatuno.designsystem.window.windowClassOf
import com.gatuno.features.browse.components.organisms.searchText
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The columns by the width of the window and the choice (`BOOK-C8`), and the texts of the filter fields. */
class BooksLayoutTest {
    private fun columns(
        window: Int,
        mode: BrowseLayoutMode,
        chosen: Int = 3,
    ): Int {
        val rail = if (window >= 600) 80 else 0
        return BooksLayout(windowClassOf(window.dp), (window - rail).dp, layout(mode, chosen)).columns
    }

    @Test
    fun `a phone has the chosen columns, and one in the list`() {
        assertEquals(listOf(1, 2, 3, 4), (1..4).map { columns(390, BrowseLayoutMode.GRID, it) })
        assertEquals(listOf(1, 2, 3, 4), (1..4).map { columns(390, BrowseLayoutMode.COVER_ONLY, it) })
        assertEquals(1, columns(390, BrowseLayoutMode.ROWS))
        assertEquals(1, columns(599, BrowseLayoutMode.ROWS))
    }

    @Test
    fun `a wider window has the columns that fit and ignores the choice`() {
        assertEquals(listOf(4, 4, 2), BrowseLayoutMode.entries.map { columns(834, it) }.sortedDescending())
        assertEquals(listOf(6, 6, 3), BrowseLayoutMode.entries.map { columns(1194, it) }.sortedDescending())
        assertEquals(2, columns(600, BrowseLayoutMode.GRID))
        assertEquals(1, columns(600, BrowseLayoutMode.ROWS))
    }

    @Test
    fun `a year has up to four digits and does not start with a zero`() {
        val typed = listOf("20", "19999", "0", "0020", "a2b0", "-5", "20.5", "٢٠")
        val years = typed.map { yearText(TextFieldValue(it)).text }
        assertEquals(listOf("20", "1999", "", "20", "20", "5", "205", ""), years)
    }

    @Test
    fun `options are found without accents or case, in blocks, with the chosen ones first`() {
        val names = (1..60).map { "Tag $it" } + "Ação"
        val index = OptionIndex(options(*names.toTypedArray()), first = setOf("id Tag 50"))
        val all = index.blocks("")
        assertEquals(listOf(48, 13), all.map { it.options.size })
        assertEquals(
            "Tag 50",
            all
                .first()
                .options
                .first()
                .name,
        )
        assertEquals(listOf("Ação"), index.blocks(" ACAO ").flatMap { it.options }.map { it.name })
        assertTrue(index.blocks("nothing").isEmpty())
    }

    @Test
    fun `every sort is kept by a field of the route`() {
        assertEquals(
            BrowseListSort.entries.size,
            BrowseListSort.entries
                .map { it.toRoute() }
                .toSet()
                .size,
        )
        assertEquals(BrowseListSort.entries.map { it.name }, BrowseListSort.entries.map { it.toRoute().name })
    }

    @Test
    fun `a search is at most 200 long and is not cut inside a character`() {
        assertEquals("a".repeat(200), searchText(TextFieldValue("a".repeat(500))).text)
        assertEquals("a".repeat(199), searchText(TextFieldValue("a".repeat(199) + "\uD83D\uDE00")).text)
        assertEquals("akira", searchText(TextFieldValue("akira")).text)
    }
}
