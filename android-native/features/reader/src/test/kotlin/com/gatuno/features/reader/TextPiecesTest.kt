package com.gatuno.features.reader

import androidx.compose.ui.unit.IntSize
import com.gatuno.core.ffi.TextBlock
import com.gatuno.core.ffi.TextListItem
import com.gatuno.core.ffi.TextListKind
import com.gatuno.core.ids.ImageSource
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

private val image = PieceContent.Image(ImageSource("a.png"), "A")

/** How the blocks become the items of the list, and how a place of a block is found in them. */
class TextPiecesTest {
    @Test
    fun every_block_has_a_piece_of_its_kind_also_one_that_draws_nothing() {
        val pieces =
            piecesOf(
                listOf(
                    TextBlock.Heading(1u, words("h")),
                    paragraph("p"),
                    TextBlock.Code(null, "c"),
                    TextBlock.Rule,
                    TextBlock.Image(ImageSource("a.png"), "A"),
                    TextBlock.ListBlock(TextListKind.Bulleted, emptyList()),
                ),
            )

        assertEquals(listOf(0, 1, 2, 3, 4, 5), pieces.map { it.block })
        assertEquals(
            listOf("Heading", "Paragraph", "Code", "Rule", "Image", "Empty"),
            pieces.map { it.content::class.simpleName },
        )
        assertEquals(image, pieces[4].content)
    }

    @Test
    fun a_long_run_of_text_is_cut_at_spaces_into_pieces_that_lose_nothing() {
        val text = "word ".repeat(50_000)

        val pieces = piecesOf(listOf(paragraph(text), TextBlock.Code(null, "x".repeat(9_000))))

        val prose = pieces.filter { it.block == 0 }
        val drawn = prose.map { (it.content as PieceContent.Paragraph).runs.joinToString("") { run -> run.text } }
        assertEquals(text, drawn.joinToString(""))
        assertTrue(drawn.all { it.length <= PIECE_CHARACTERS && it.endsWith(" ") })
        assertEquals(listOf(Gap.Block) + List(prose.size - 1) { Gap.None }, prose.map { it.gap })
        assertEquals(drawn.runningFold(0) { sum, each -> sum + each.length }.dropLast(1), prose.map { it.start })
        assertEquals(3, pieces.count { it.block == 1 })
    }

    @Test
    fun a_cut_never_parts_the_two_halves_of_a_character() {
        val groups = split(listOf(Run("ab\uD83D\uDE00cd")), 3)

        assertEquals(listOf("ab", "\uD83D\uDE00c", "d"), groups.map { runs -> runs.joinToString("") { it.text } })
    }

    @Test
    fun a_list_and_a_quote_mark_only_their_first_piece() {
        val item = TextListItem(listOf(TextBlock.Quote(listOf(paragraph("a"), paragraph("b")))))

        val pieces = piecesOf(listOf(TextBlock.ListBlock(TextListKind.Numbered(4), listOf(item))))

        assertEquals(
            listOf(
                listOf(Decor.Marker("4.", shown = true), Decor.Quote(starts = true)),
                listOf(Decor.Marker("4.", shown = false), Decor.Quote(starts = false)),
            ),
            pieces.map { it.decor },
        )
    }

    @Test
    fun a_place_of_a_block_is_found_in_its_pieces_and_back() {
        val map = TextMap(piecesOf(listOf(paragraph("a"), paragraph("word ".repeat(4_000)))))

        for (fraction in listOf(0.0, 0.2, 0.5, 0.999, 1.0)) {
            val spot = map.spot(map.locate(Spot(1, fraction)))
            assertEquals(1, spot.block)
            assertEquals(fraction, spot.fraction, 1e-9)
        }
        assertTrue(map.locate(Spot(1, 0.5)).piece > 1)
        assertEquals(PiecePlace(map.pieces.lastIndex, 1.0), map.locate(Spot(7, 0.0)))
    }

    @Test
    fun the_size_of_an_image_is_kept_for_when_it_comes_back() {
        val images = Images()
        images.slot(3, image) {}.onShape(IntSize(40, 20))

        assertEquals(IntSize(40, 20), images.slot(3, image) {}.shape)
        assertEquals(null, images.slot(4, image) {}.shape)
    }
}
