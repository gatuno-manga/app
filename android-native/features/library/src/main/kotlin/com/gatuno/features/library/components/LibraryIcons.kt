package com.gatuno.features.library.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

private const val VIEWPORT = 24f
private const val STROKE = 2f

// The tint of the host replaces this colour but keeps its alpha, so it must be opaque: a path painted
// with an unspecified colour is transparent, and the icon does not show on a device.
@Suppress("HardcodedColor")
private val Ink = SolidColor(Color.Black)

private fun lucide(
    name: String,
    path: String,
): ImageVector =
    ImageVector
        .Builder(name, 24.dp, 24.dp, VIEWPORT, VIEWPORT)
        .addPath(
            pathData = addPathNodes(path),
            stroke = Ink,
            strokeLineWidth = STROKE,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ).build()

/** Lucide `bookmark` (ISC), for the "coming soon" view. */
internal val BookmarkIcon: ImageVector =
    lucide("Bookmark", "m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z")
