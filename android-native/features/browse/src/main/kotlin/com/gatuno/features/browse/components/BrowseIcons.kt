package com.gatuno.features.browse.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

private const val VIEWPORT = 24f
private const val STROKE = 2f

// Opaque, so that the tint of the host shows (see `LucideIcons` of the design system).
@Suppress("HardcodedColor")
private val Ink = SolidColor(Color.Black)

private fun lucide(
    name: String,
    vararg paths: String,
): ImageVector =
    ImageVector
        .Builder(name, 24.dp, 24.dp, VIEWPORT, VIEWPORT)
        .apply {
            paths.forEach {
                addPath(
                    pathData = addPathNodes(it),
                    stroke = Ink,
                    strokeLineWidth = STROKE,
                    strokeLineCap = StrokeCap.Round,
                    strokeLineJoin = StrokeJoin.Round,
                )
            }
        }.build()

/** The Lucide glyphs (ISC) of the books list that the design system does not have. */
internal object BrowseIcons {
    val Search = lucide("Search", "M19 11a8 8 0 1 1-16 0a8 8 0 0 1 16 0z", "m21 21-4.34-4.34")
    val Close = lucide("X", "M18 6 6 18", "m6 6 12 12")
    val Sort = lucide("ArrowUpDown", "m21 16-4 4-4-4", "M17 20V4", "m3 8 4-4 4 4", "M7 4v16")
    val Filter = lucide("ListFilter", "M3 6h18", "M7 12h10", "M10 18h4")
    val ChevronDown = lucide("ChevronDown", "m6 9 6 6 6-6")
    val Check = lucide("Check", "M20 6 9 17l-5-5")
    val Rows = lucide("List", "M3 12h.01", "M3 18h.01", "M3 6h.01", "M8 12h13", "M8 18h13", "M8 6h13")
    val ViewOptions =
        lucide(
            "SlidersHorizontal",
            "M21 4h-7",
            "M10 4H3",
            "M21 12h-9",
            "M8 12H3",
            "M21 20h-5",
            "M12 20H3",
            "M14 2v4",
            "M8 10v4",
            "M16 18v4",
        )
    val Grid =
        lucide(
            "Grid2x2",
            "M12 3v18",
            "M3 12h18",
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
        )
    val Covers =
        lucide(
            "Image",
            "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
            "M11 9a2 2 0 1 1-4 0a2 2 0 0 1 4 0z",
            "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
        )
}
