package com.gatuno.designsystem.components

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

/** Lucide `wifi-off` (ISC), for the offline empty view. */
internal val WifiOffIcon: ImageVector =
    lucide(
        "WifiOff",
        "M12 20h.01",
        "M8.5 16.429a5 5 0 0 1 7 0",
        "M5 12.859a10 10 0 0 1 5.17-2.69",
        "M19 12.859a10 10 0 0 0-2.007-1.523",
        "M2 8.82a15 15 0 0 1 4.177-2.643",
        "M22 8.82a15 15 0 0 0-11.288-3.764",
        "m2 2 20 20",
    )

/** Lucide `cloud-off` (ISC), for the offline banner. */
internal val CloudOffIcon: ImageVector =
    lucide(
        "CloudOff",
        "M10.94 5.274A7 7 0 0 1 15.71 10h1.79a4.5 4.5 0 0 1 4.222 6.057",
        "M18.796 18.81A4.5 4.5 0 0 1 17.5 19H9A7 7 0 0 1 5.79 5.78",
        "m2 2 20 20",
    )

/** Lucide `image` (ISC), for the image that could not be shown. */
internal val ImageIcon: ImageVector =
    lucide(
        "Image",
        "M5 3h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z",
        "M11 9a2 2 0 1 1-4 0a2 2 0 0 1 4 0z",
        "m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21",
    )

/** Lucide `house` (ISC), for the home tab. */
internal val HouseIcon: ImageVector =
    lucide(
        "House",
        "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8",
        "M3 10a2 2 0 0 1 .709-1.528l7-5.999a2 2 0 0 1 2.582 0l7 5.999A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
    )

/** Lucide `library` (ISC), for the library tab. */
internal val LibraryIcon: ImageVector =
    lucide(
        "Library",
        "m16 6 4 14",
        "M12 6v14",
        "M8 8v12",
        "M4 4v16",
    )

/** Lucide `book-open` (ISC), for the browse tab. */
internal val BookOpenIcon: ImageVector =
    lucide(
        "BookOpen",
        "M12 7v14",
        "M3 18a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h5a4 4 0 0 1 4 4 4 4 0 0 1 4-4h5a1 1 0 0 1 1 1" +
            "v13a1 1 0 0 1-1 1h-6a3 3 0 0 0-3 3 3 3 0 0 0-3-3z",
    )

/** Lucide `arrow-left` (ISC), for a back action. */
internal val ArrowLeftIcon: ImageVector =
    lucide(
        "ArrowLeft",
        "m12 19-7-7 7-7",
        "M19 12H5",
    )

/** The Lucide glyphs the shell draws, for a host that builds its tabs and its back action. */
object ShellIcons {
    val Home: ImageVector get() = HouseIcon
    val Library: ImageVector get() = LibraryIcon
    val Browse: ImageVector get() = BookOpenIcon
    val Back: ImageVector get() = ArrowLeftIcon
}

/** Lucide `file-text` (ISC), for a document the app does not open. */
internal val FileTextIcon: ImageVector =
    lucide(
        "FileText",
        "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z",
        "M14 2v4a2 2 0 0 0 2 2h4",
        "M10 9H8",
        "M16 13H8",
        "M16 17H8",
    )
