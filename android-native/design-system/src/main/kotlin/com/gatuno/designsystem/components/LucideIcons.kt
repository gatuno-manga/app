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
    stroke: Float = STROKE,
): ImageVector =
    ImageVector
        .Builder(name, 24.dp, 24.dp, VIEWPORT, VIEWPORT)
        .apply {
            paths.forEach {
                addPath(
                    pathData = addPathNodes(it),
                    stroke = Ink,
                    strokeLineWidth = stroke,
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

/** Lucide `bookmark` (ISC), for the library tab. */
internal val BookmarkIcon: ImageVector =
    lucide(
        "Bookmark",
        "m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z",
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

/** Lucide `settings` (ISC), for the settings of the text reader. */
internal val SettingsIcon: ImageVector =
    lucide(
        "Settings",
        "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73" +
            "l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73" +
            "l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44" +
            "a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39" +
            "a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73" +
            "l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z",
        "M15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0z",
    )

/** The Lucide glyphs (ISC) of the reading history. */
object HistoryIcons {
    /** Lucide `clock`, over an empty history. */
    val Empty: ImageVector get() = DownloadIcons.Queued

    /** Lucide `book-open`, which opens the book of an entry. */
    val Book: ImageVector get() = BookOpenIcon
}

/** The Lucide glyphs the shell draws, for a host that builds its tabs and its back action. */
object ShellIcons {
    val Home: ImageVector get() = HouseIcon
    val Library: ImageVector get() = BookmarkIcon
    val Browse: ImageVector get() = BookOpenIcon
    val Back: ImageVector get() = ArrowLeftIcon

    /** Lucide `x`, for what is left as a whole, such as a selection. */
    val Close: ImageVector = lucide("X", "M18 6 6 18", "m6 6 12 12")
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

/** Lucide `link` (ISC), for an address that opens outside the app. */
internal val LinkIcon: ImageVector =
    lucide(
        "Link",
        "M10 13a5 5 0 0 0 7.54.54l3-3a5 5 0 0 0-7.07-7.07l-1.72 1.71",
        "M14 11a5 5 0 0 0-7.54-.54l-3 3a5 5 0 0 0 7.07 7.07l1.71-1.71",
    )

/** The Lucide glyphs of the rows of a list. */
object ListIcons {
    val Open: ImageVector get() = ArrowRightIcon
    val Document: ImageVector get() = FileTextIcon
    val Theme: ImageVector get() = ContrastIcon
    val Lock: ImageVector get() = LockIcon
    val Download: ImageVector get() = DownloadIcon
    val Server: ImageVector get() = GlobeIcon
    val Hidden: ImageVector get() = LucideEyeOffIcon
    val Source: ImageVector get() = LinkIcon
    val Settings: ImageVector get() = SettingsIcon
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

/** Lucide `calendar` (ISC), for the date of something. */
internal val CalendarIcon: ImageVector =
    lucide(
        "Calendar",
        "M8 2v4",
        "M16 2v4",
        "M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z",
        "M3 10h18",
    )

/** The Lucide glyphs of a note in a page. */
object NoteIcons {
    val Info: ImageVector get() = InfoIcon
    val Alert: ImageVector get() = AlertCircleIcon
    val Date: ImageVector get() = CalendarIcon
}

/** Lucide `minus` (ISC), one step down. */
internal val MinusIcon: ImageVector = lucide("Minus", "M5 12h14")

/** Lucide `chevron-down` (ISC), a control that opens a menu. */
internal val ChevronDownIcon: ImageVector = lucide("ChevronDown", "m6 9 6 6 6-6")

/** Lucide `type` (ISC), the font and its size. */
internal val TypeIcon: ImageVector =
    lucide("Type", "M12 4v16", "M4 7V5a1 1 0 0 1 1-1h14a1 1 0 0 1 1 1v2", "M9 20h6")

/** Lucide `align-justify` (ISC), the line height. */
internal val AlignJustifyIcon: ImageVector = lucide("AlignJustify", "M3 6h18", "M3 12h18", "M3 18h18")

/** Lucide `align-left` (ISC), the alignment. */
internal val AlignLeftIcon: ImageVector = lucide("AlignLeft", "M21 6H3", "M15 12H3", "M17 18H3")

/** Lucide `move-horizontal` (ISC), the letter spacing. */
internal val MoveHorizontalIcon: ImageVector =
    lucide("MoveHorizontal", "m18 8 4 4-4 4", "M2 12h20", "m6 8-4 4 4 4")

/** Lucide `hash` (ISC), the word spacing. */
internal val HashIcon: ImageVector = lucide("Hash", "M4 9h16", "M4 15h16", "M10 3 8 21", "M16 3l-2 18")

/** Lucide `wrap-text` (ISC), the line width. */
internal val WrapTextIcon: ImageVector =
    lucide("WrapText", "M3 6h18", "M3 12h15a3 3 0 1 1 0 6h-4", "m16 16-2 2 2 2", "M3 18h7")

/** Lucide `italic` (ISC), the suppressed italics. */
internal val ItalicIcon: ImageVector = lucide("Italic", "M19 4h-9", "M14 20H5", "M15 4 9 20")

/** Lucide `layers` (ISC), the reading ruler. */
internal val LayersIcon: ImageVector =
    lucide(
        "Layers",
        "m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z",
        "m22 12.5-9.17 4.16a2 2 0 0 1-1.66 0L2 12.5",
        "m22 17.5-9.17 4.16a2 2 0 0 1-1.66 0L2 17.5",
    )

/** Lucide `eye` (ISC), the reading accessibility. */
internal val LucideEyeIcon: ImageVector =
    lucide("LucideEye", "M2 12s3-7 10-7 10 7 10 7-3 7-10 7-10-7-10-7Z", "M12 9a3 3 0 1 0 0 6 3 3 0 1 0 0-6")

/** Lucide `eye-off` (ISC), the sensitive content. */
internal val LucideEyeOffIcon: ImageVector =
    lucide(
        "LucideEyeOff",
        "M9.88 9.88a3 3 0 1 0 4.24 4.24",
        "M10.73 5.08A10.43 10.43 0 0 1 12 5c7 0 10 7 10 7a13.16 13.16 0 0 1-1.67 2.68",
        "M6.61 6.61A13.526 13.526 0 0 0 2 12s3 7 10 7a9.74 9.74 0 0 0 5.39-1.61",
        "M2 2l20 20",
    )

/** The Lucide glyphs (ISC) of the chapters of a book: how one is delivered and how far it was read. */
object ChapterIcons {
    /** The language filter of the chapter list. */
    val Language: ImageVector get() = GlobeIcon

    val Pictures: ImageVector get() = ImageIcon
    val Document: ImageVector get() = FileTextIcon
    val Text: ImageVector get() = AlignLeftIcon
    val Started: ImageVector get() = BookOpenIcon
    val Read: ImageVector get() = LucideEyeIcon

    /** Lucide `eye-closed`. */
    val Unread: ImageVector =
        lucide(
            "EyeClosed",
            "m15 18-.722-3.25",
            "M2 8a10.645 10.645 0 0 0 20 0",
            "m20 15-1.726-2.05",
            "m4 15 1.726-2.05",
            "m9 18 .722-3.25",
        )

    /** Lucide `check-check`. */
    val Completed: ImageVector = lucide("CheckCheck", "M18 6 7 17l-5-5", "m22 10-7.5 7.5L13 16")

    /** Lucide `circle-check`, to pick chapters. */
    val Select: ImageVector = lucide("CircleCheck", "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z", "m9 12 2 2 4-4")

    /** Lucide `arrow-up-down`, the order of the list. */
    val Order: ImageVector = lucide("ArrowUpDown", "m21 16-4 4-4-4", "M17 20V4", "m3 8 4-4 4 4", "M7 4v16")
}

/** Lucide `pause` and `play` (ISC) at 10 dp in a ring, with a stroke of 1.5 dp there. */
private const val RING_STROKE = 3.6f

/** The two bars of Lucide `pause`. */
private const val PAUSE_RIGHT = "M15 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1h-2a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z"
private const val PAUSE_LEFT = "M7 4h2a1 1 0 0 1 1 1v14a1 1 0 0 1-1 1H7a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1z"

/** The Lucide glyphs (ISC) of the download of a chapter: one for each state. */
object DownloadIcons {
    val Download: ImageVector get() = DownloadIcon
    val WaitingForConnection: ImageVector get() = CloudOffIcon
    val Failed: ImageVector get() = AlertCircleIcon
    val Done: ImageVector get() = CheckIcon

    /** Lucide `clock`. */
    val Queued: ImageVector = lucide("Clock", "M22 12a10 10 0 1 1-20 0a10 10 0 0 1 20 0z", "M12 6v6l4 2")

    /** Lucide `wifi`. */
    val WaitingForNetwork: ImageVector =
        lucide(
            "Wifi",
            "M12 20h.01",
            "M2 8.82a15 15 0 0 1 20 0",
            "M5 12.859a10 10 0 0 1 14 0",
            "M8.5 16.429a5 5 0 0 1 7 0",
        )

    /** Lucide `pause`, in a ring. */
    val Pause: ImageVector =
        lucide(
            "Pause",
            PAUSE_RIGHT,
            PAUSE_LEFT,
            stroke = RING_STROKE,
        )

    /** Lucide `play`, in a ring. */
    val Resume: ImageVector = lucide("Play", "m6 3 14 9-14 9V3z", stroke = RING_STROKE)
}

/** The Lucide glyphs (ISC) of the downloads of a book or of all, at their own size. */
object DownloadActionIcons {
    val Open: ImageVector get() = BookOpenIcon

    /** Lucide `ellipsis-vertical`. */
    val More: ImageVector =
        lucide(
            "EllipsisVertical",
            "M13 12a1 1 0 1 1-2 0a1 1 0 0 1 2 0z",
            "M13 5a1 1 0 1 1-2 0a1 1 0 0 1 2 0z",
            "M13 19a1 1 0 1 1-2 0a1 1 0 0 1 2 0z",
        )

    /** Lucide `pause`. */
    val Pause: ImageVector = lucide("Pause", PAUSE_RIGHT, PAUSE_LEFT)

    /** Lucide `play`. */
    val Resume: ImageVector = lucide("Play", "m6 3 14 9-14 9V3z")

    /** Lucide `refresh-ccw`. */
    val Retry: ImageVector =
        lucide(
            "RefreshCcw",
            "M21 12a9 9 0 0 0-9-9 9.75 9.75 0 0 0-6.74 2.74L3 8",
            "M3 3v5h5",
            "M3 12a9 9 0 0 0 9 9 9.75 9.75 0 0 0 6.74-2.74L21 16",
            "M16 16h5v5",
        )

    /** Lucide `trash-2`. */
    val Delete: ImageVector =
        lucide(
            "Trash2",
            "M3 6h18",
            "M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6",
            "M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2",
            "M10 11v6",
            "M14 11v6",
        )

    /** Lucide `triangle-alert`, for little space. */
    val Warning: ImageVector =
        lucide(
            "TriangleAlert",
            "m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3",
            "M12 9v4",
            "M12 17h.01",
        )
}
