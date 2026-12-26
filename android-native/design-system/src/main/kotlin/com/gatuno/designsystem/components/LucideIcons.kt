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

// The tint of the host replaces this colour but keeps its alpha, so it must be opaque: a path painted
// with an unspecified colour is transparent, and the icon does not show on a device.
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

/** Lucide `circle-alert` (ISC), for a message that says what failed. */
internal val AlertCircleIcon: ImageVector =
    lucide(
        "AlertCircle",
        "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z",
        "M12 8v4",
        "M12 16h.01",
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

/** Lucide `user` (ISC), for a guest and for a user with no photo. */
internal val UserIcon: ImageVector =
    lucide(
        "User",
        "M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2",
        "M16 7a4 4 0 1 1-8 0a4 4 0 0 1 8 0z",
    )

/** Lucide `plus` (ISC), for an action that adds or asks for something. */
internal val PlusIcon: ImageVector = lucide("Plus", "M5 12h14", "M12 5v14")

/** Lucide `download` (ISC), for an action that downloads. */
internal val DownloadIcon: ImageVector =
    lucide(
        "Download",
        "M12 15V3",
        "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
        "m7 10 5 5 5-5",
    )

/** Lucide `pencil` (ISC), `edit-2` in the Figma set, for an action that changes something. */
internal val PencilIcon: ImageVector =
    lucide(
        "Pencil",
        "M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352" +
            "a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z",
        "m15 5 4 4",
    )

/** Lucide `smartphone` (ISC), for another app of the device, and for its camera: the Figma set has no camera. */
internal val SmartphoneIcon: ImageVector =
    lucide(
        "Smartphone",
        "M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z",
        "M12 18h.01",
    )

/** Lucide `copy` (ISC). */
internal val CopyIcon: ImageVector =
    lucide(
        "Copy",
        "M10 8h10a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H10a2 2 0 0 1-2-2V10a2 2 0 0 1 2-2z",
        "M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2",
    )

/** Lucide `share-2` (ISC). */
internal val ShareIcon: ImageVector =
    lucide(
        "Share",
        "M21 5a3 3 0 1 1-6 0a3 3 0 0 1 6 0z",
        "M9 12a3 3 0 1 1-6 0a3 3 0 0 1 6 0z",
        "M21 19a3 3 0 1 1-6 0a3 3 0 0 1 6 0z",
        "M8.59 13.51l6.83 3.98",
        "M15.41 6.51l-6.82 3.98",
    )

/** Lucide `arrow-right` (ISC), at the end of a row of a list. */
internal val ArrowRightIcon: ImageVector =
    lucide(
        "ArrowRight",
        "M5 12h14",
        "m12 5 7 7-7 7",
    )

/** Lucide `upload` (ISC), for an action that hands files to another app. */
internal val UploadIcon: ImageVector =
    lucide(
        "Upload",
        "M12 3v12",
        "m17 8-5-5-5 5",
        "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4",
    )

/** Lucide `file` (ISC). */
internal val FileIcon: ImageVector =
    lucide(
        "File",
        "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z",
        "M14 2v4a2 2 0 0 0 2 2h4",
    )

/** Lucide `contrast` (ISC), for the theme. */
internal val ContrastIcon: ImageVector =
    lucide(
        "Contrast",
        "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z",
        "M12 18a6 6 0 0 0 0-12v12z",
    )

/** Lucide `lock` (ISC), for the app lock. */
internal val LockIcon: ImageVector =
    lucide(
        "Lock",
        "M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z",
        "M7 11V7a5 5 0 0 1 10 0v4",
    )

/** Lucide `globe` (ISC), for the server. */
internal val GlobeIcon: ImageVector =
    lucide(
        "Globe",
        "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z",
        "M12 2a14.5 14.5 0 0 0 0 20a14.5 14.5 0 0 0 0-20",
        "M2 12h20",
    )

/** The Lucide glyphs of the rows of a list. */
object ListIcons {
    val Open: ImageVector get() = ArrowRightIcon
    val Document: ImageVector get() = FileTextIcon
    val Theme: ImageVector get() = ContrastIcon
    val Lock: ImageVector get() = LockIcon
    val Download: ImageVector get() = DownloadIcon
    val Server: ImageVector get() = GlobeIcon
}

/** The Lucide glyphs a feature gives to a button of the design system. */
object ActionIcons {
    val Add: ImageVector get() = PlusIcon
    val Edit: ImageVector get() = PencilIcon
    val Gallery: ImageVector get() = ImageIcon
    val Camera: ImageVector get() = SmartphoneIcon
    val OpenApp: ImageVector get() = SmartphoneIcon
    val Copy: ImageVector get() = CopyIcon
    val Share: ImageVector get() = ShareIcon
    val Export: ImageVector get() = UploadIcon
    val File: ImageVector get() = FileIcon
}

/** The Lucide glyph that stands for a person: a guest, or a user with no photo. */
object ProfileIcons {
    val Person: ImageVector get() = UserIcon
}

/** Lucide `check` (ISC), for the chosen segment of a control. */
internal val CheckIcon: ImageVector = lucide("Check", "M20 6 9 17l-5-5")

/** Lucide `info` (ISC), for a note that explains. */
internal val InfoIcon: ImageVector =
    lucide(
        "Info",
        "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z",
        "M12 16v-4",
        "M12 8h.01",
    )

/** The Lucide glyphs of a note in a page. */
object NoteIcons {
    val Info: ImageVector get() = InfoIcon
}

/** Lucide `link` (ISC), for an address that opens outside the app. */
internal val LinkIcon: ImageVector =
    lucide(
        "Link",
        "M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71",
        "M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71",
    )

/** The Lucide glyphs of the about page. */
object AboutIcons {
    val Licences: ImageVector get() = FileTextIcon
    val Source: ImageVector get() = LinkIcon
}
