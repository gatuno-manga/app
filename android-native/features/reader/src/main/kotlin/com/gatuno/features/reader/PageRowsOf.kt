package com.gatuno.features.reader

import androidx.compose.ui.unit.IntSize
import com.gatuno.designsystem.image.PageRows
import com.gatuno.designsystem.image.PageSize
import com.gatuno.designsystem.image.TileCut

/** The largest side of a decoded picture that a GPU takes as a texture. */
private const val MAX_SIDE = 4096

/** A page that decodes taller than this is cut into parts of [PART_HEIGHT]. */
private const val WHOLE_HEIGHT = 3072
private const val PART_HEIGHT = 2048

/** The file is decoded with up to this many pixels for one of the column, which a double tap needs. */
private const val DECODED_ZOOM = 2

/**
 * How a page file of [size] is decoded for a column [column] pixels wide: one whole picture, or
 * parts of it one under the other. A picture is no wider than [DECODED_ZOOM] times the column, which
 * is as sharp as 200% can show, and no side of it is over [MAX_SIDE].
 */
internal fun rowsOf(
    size: PageSize,
    column: Int,
): List<PageRows> {
    val width = decodedWidth(size, column)
    // The rows of the whole page once it is that wide.
    val height = size.height.toLong() * width / size.width
    if (!size.tileable || height <= WHOLE_HEIGHT) {
        return listOf(PageRows(0 until size.height, sampleFor(size.width, width), TileCut.Whole))
    }
    val sample = sampleFor(size.width, width)
    val part = (PART_HEIGHT.toLong() * size.width / width).toInt().coerceAtLeast(1)
    return (0 until size.height step part).map { top ->
        PageRows(top until minOf(top + part, size.height), sample, TileCut.Part)
    }
}

/** The pixels the picture of [rows] of a page of [size] is held with: never 0 on a side. */
internal fun decodedSize(
    size: PageSize,
    rows: PageRows,
    column: Int,
): IntSize {
    val width = decodedWidth(size, column)
    val height = (rows.lines.count().toLong() * width / size.width).toInt()
    return IntSize(width, height.coerceIn(1, MAX_SIDE))
}

private fun decodedWidth(
    size: PageSize,
    column: Int,
): Int {
    var width = minOf(size.width, column.coerceAtLeast(1) * DECODED_ZOOM, MAX_SIDE)
    // A file that cannot be cut is one picture, whose height is bounded too.
    if (!size.tileable && size.height.toLong() * width / size.width > MAX_SIDE) {
        width = (MAX_SIDE.toLong() * size.width / size.height).toInt()
    }
    return width.coerceAtLeast(1)
}

/** The largest power of 2 that a file [width] wide can be read with and stay [target] wide. */
private fun sampleFor(
    width: Int,
    target: Int,
): Int {
    var sample = 1
    while (width / (sample * 2) >= target) sample *= 2
    return sample
}
