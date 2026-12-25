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

// The icon is tinted by its host, so the paint colour is unspecified.
private val Ink = SolidColor(Color.Unspecified)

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

/** Lucide `user` (ISC), for a guest and for a user with no photo. */
internal val UserIcon: ImageVector =
    lucide("User", "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2M16 7a4 4 0 1 1-8 0a4 4 0 0 1 8 0z")
