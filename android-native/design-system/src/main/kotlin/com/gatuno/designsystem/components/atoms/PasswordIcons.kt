package com.gatuno.designsystem.components.atoms

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

private const val VIEWPORT = 24f
private const val SLASH_START = 3f
private const val SLASH_END = 21f
private const val SLASH_WIDTH = 2f
private const val EYE_PATH =
    "M12,4.5C7,4.5 2.73,7.61 1,12c1.73,4.39 6,7.5 11,7.5s9.27,-3.11 11,-7.5c-1.73,-4.39 -6,-7.5 -11,-7.5z" +
        "M12,17c-2.76,0 -5,-2.24 -5,-5s2.24,-5 5,-5 5,2.24 5,5 -2.24,5 -5,5z" +
        "M12,9c-1.66,0 -3,1.34 -3,3s1.34,3 3,3 3,-1.34 3,-3 -1.34,-3 -3,-3z"

// The tint of the host replaces this colour but keeps its alpha, so it must be opaque: a path painted
// with an unspecified colour is transparent, and the icon does not show on a device.
@Suppress("HardcodedColor")
private val Ink = SolidColor(Color.Black)

private fun eyeBuilder(name: String): ImageVector.Builder =
    ImageVector.Builder(name, 24.dp, 24.dp, VIEWPORT, VIEWPORT).addPath(pathData = addPathNodes(EYE_PATH), fill = Ink)

/** The glyph of the show-password toggle. */
internal val EyeIcon: ImageVector = eyeBuilder("Eye").build()

/** The glyph of the hide-password toggle. */
internal val EyeOffIcon: ImageVector =
    eyeBuilder("EyeOff")
        .path(stroke = Ink, strokeLineWidth = SLASH_WIDTH, strokeLineCap = StrokeCap.Round) {
            moveTo(SLASH_START, SLASH_START)
            lineTo(SLASH_END, SLASH_END)
        }.build()
