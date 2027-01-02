package com.gatuno.features.reader

import androidx.compose.runtime.Immutable
import com.gatuno.core.ffi.ReaderPlace

private const val WHOLE = 1_000

/** Less than the rounding of a fraction of a block may lose. */
private const val ROUNDING = 1e-6

/** A place as a fraction of a block, finer than the thousandths that cross to Rust. */
@Immutable
internal data class TextSpot(
    val block: Int,
    val fraction: Double,
) {
    fun place(): ReaderPlace =
        ReaderPlace(block.toUInt(), (fraction * WHOLE + ROUNDING).toInt().coerceIn(0, WHOLE).toUShort())

    companion object {
        val TOP = TextSpot(0, 0.0)

        fun of(place: ReaderPlace) = TextSpot(place.block.toInt(), place.thousandths.toInt().toDouble() / WHOLE)
    }
}

/** A piece and how much of it is before a place, from 0 to 1. */
@Immutable
internal data class PiecePlace(
    val piece: Int,
    val fraction: Double,
)

/** Between the places of the blocks, which Rust knows, and the pieces the list draws. */
internal class TextMap(
    val pieces: List<Piece>,
) {
    private val weights = IntArray((pieces.lastOrNull()?.block ?: -1) + 1)
    private val firsts = IntArray(weights.size) { -1 }

    init {
        pieces.forEachIndexed { index, piece ->
            weights[piece.block] += piece.weight
            if (firsts[piece.block] < 0) firsts[piece.block] = index
        }
    }

    val isEmpty: Boolean get() = pieces.isEmpty()

    /** The end of the text. */
    val end: TextSpot get() = TextSpot(weights.lastIndex.coerceAtLeast(0), 1.0)

    fun spot(place: PiecePlace): TextSpot {
        val piece = pieces[place.piece]
        val characters = piece.start + place.fraction * piece.weight
        return TextSpot(piece.block, characters / weights[piece.block])
    }

    /** The piece of [spot]; one past the end is the end. */
    fun locate(spot: TextSpot): PiecePlace {
        if (spot.block > weights.lastIndex) return PiecePlace(pieces.lastIndex, 1.0)
        val block = spot.block.coerceAtLeast(0)
        val characters = spot.fraction.coerceIn(0.0, 1.0) * weights[block]
        var index = firsts[block]
        while (index < pieces.lastIndex && next(index, block, characters)) index++
        val piece = pieces[index]
        return PiecePlace(index, ((characters - piece.start) / piece.weight).coerceIn(0.0, 1.0))
    }

    private fun next(
        index: Int,
        block: Int,
        characters: Double,
    ): Boolean = pieces[index + 1].block == block && pieces[index + 1].start <= characters
}

/** An item of the list on the screen: its index, where it starts and how tall it is, in pixels. */
@Immutable
internal data class ItemBox(
    val index: Int,
    val offset: Int,
    val size: Int,
)

/** The list index of the first piece: the chapter title is before it. */
internal const val TITLE_ITEMS = 1

/**
 * The places at the heights of the screen. [gap] is the room above the text of the item of an
 * index, in pixels, which is no part of it.
 */
internal class TextScreen(
    private val map: TextMap,
    private val boxes: List<ItemBox>,
    private val gap: (Int) -> Int,
) {
    /** The place at the height [at], for the top edge of a screen or its middle. */
    fun at(at: Int): TextSpot? = spot(boxes.firstOrNull { it.offset + it.size > at } ?: boxes.lastOrNull(), at)

    /** The place at the height [at], for the bottom edge: an item that ends there is all above it. */
    fun until(at: Int): TextSpot? {
        val box = boxes.firstOrNull { it.offset + it.size >= at } ?: boxes.lastOrNull()
        return spot(box, at)
    }

    private fun spot(
        box: ItemBox?,
        at: Int,
    ): TextSpot? {
        if (box == null || map.isEmpty) return null
        val piece = box.index - TITLE_ITEMS
        return when {
            piece < 0 -> TextSpot.TOP
            piece > map.pieces.lastIndex -> map.end
            else -> {
                val room = gap(box.index)
                val height = (box.size - room).coerceAtLeast(1)
                val fraction = (at - box.offset - room).toDouble() / height
                map.spot(PiecePlace(piece, fraction.coerceIn(0.0, 1.0)))
            }
        }
    }
}
