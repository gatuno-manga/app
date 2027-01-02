package com.gatuno.features.reader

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
 * parts of it one under the other. No picture is larger than [MAX_SIDE] on a side. A file that
 * cannot be cut is one picture, sampled as far as it takes.
 */
internal fun rowsOf(
    size: PageSize,
    column: Int,
): List<PageRows> {
    var sample = 1
    while (size.width / (sample * 2) >= column.coerceAtLeast(1) * DECODED_ZOOM) sample *= 2
    while (size.width / sample > MAX_SIDE) sample *= 2
    while (!size.tileable && size.height / sample > MAX_SIDE) sample *= 2
    if (!size.tileable || size.height / sample <= WHOLE_HEIGHT) {
        return listOf(PageRows(0 until size.height, sample, TileCut.Whole))
    }
    val part = PART_HEIGHT * sample
    return (0 until size.height step part).map { top ->
        PageRows(top until minOf(top + part, size.height), sample, TileCut.Part)
    }
}
