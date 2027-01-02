package com.gatuno.designsystem.components

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.VectorPath
import com.gatuno.designsystem.components.atoms.EyeIcon
import com.gatuno.designsystem.components.atoms.EyeOffIcon
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A tint keeps the alpha of what it paints over, so an icon whose paths are not opaque is not seen. */
class IconsTest {
    private val icons: List<ImageVector> =
        listOf(
            WifiOffIcon,
            CloudOffIcon,
            AlertCircleIcon,
            ImageIcon,
            ShellIcons.Home,
            ShellIcons.Library,
            ShellIcons.Browse,
            ShellIcons.Back,
            FileTextIcon,
            UserIcon,
            ActionIcons.Add,
            ActionIcons.Edit,
            ActionIcons.Gallery,
            ActionIcons.Camera,
            DownloadIcon,
            ActionIcons.OpenApp,
            ActionIcons.Copy,
            ActionIcons.Share,
            ListIcons.Theme,
            ListIcons.Lock,
            ListIcons.Server,
            ListIcons.Source,
            ActionIcons.Export,
            ActionIcons.File,
            ArrowRightIcon,
            EyeIcon,
            EyeOffIcon,
            ListIcons.Hidden,
            LucideEyeIcon,
            NoteIcons.Info,
            NoteIcons.Alert,
            NoteIcons.Date,
            MinusIcon,
            ChevronDownIcon,
            TypeIcon,
            AlignJustifyIcon,
            AlignLeftIcon,
            MoveHorizontalIcon,
            HashIcon,
            WrapTextIcon,
            ItalicIcon,
            LayersIcon,
            ChapterIcons.Unread,
            ChapterIcons.Completed,
            ChapterIcons.Order,
            DownloadIcons.Queued,
            DownloadIcons.WaitingForNetwork,
            DownloadIcons.Pause,
            DownloadIcons.Resume,
            DownloadIcons.Done,
        )

    @Test
    fun every_path_is_painted_with_an_opaque_colour() {
        for (icon in icons) {
            val paths = icon.root.filterIsInstance<VectorPath>()
            assertTrue(icon.name, paths.isNotEmpty())
            for (path in paths) {
                val ink = (path.stroke ?: path.fill) as SolidColor
                assertTrue(icon.name, ink.value != Color.Unspecified)
                assertEquals(icon.name, 1f, ink.value.alpha)
            }
        }
    }

    @Test
    fun `the tab of the library is the bookmark`() {
        assertEquals("Bookmark", ShellIcons.Library.name.substringAfterLast('.'))
    }
}
