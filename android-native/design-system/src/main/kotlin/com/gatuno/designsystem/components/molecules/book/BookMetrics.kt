package com.gatuno.designsystem.components.molecules.book

import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp

/**
 * The sizes of the book molecules at font scale 100, for a screen that draws a skeleton of the
 * same size (`SkeletonBlock`). The grid card and the cover-only card take the width their cell
 * gives them; the sizes here are the ones of `Core/Molecule/Livro/Card`.
 */
object BookMetrics {
    /** Width over height of every cover of a grid or cover-only card. */
    const val COVER_ASPECT_RATIO: Float = 2f / 3f

    /** The grid card at its design width: the 180 by 270 dp cover and the title area under it. */
    val Grid: DpSize = DpSize(180.dp, 312.dp)

    /** The cover of the grid card at its design width. */
    val GridCover: DpSize = DpSize(180.dp, 270.dp)

    /** The cover-only card at its design width: the cover alone. */
    val CoverOnly: DpSize = GridCover

    /** The list row at its design width, which the instance sets; the height is the cover's. */
    val Row: DpSize = DpSize(534.dp, 100.dp)

    /** The cover of the list row. */
    val RowCover: DpSize = DpSize(70.dp, 100.dp)
}
