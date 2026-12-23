package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import com.gatuno.designsystem.theme.GatunoRadius
import org.junit.Assert.assertEquals
import org.junit.Test

/** The presets against the sizes and radii `DESIGN.md` gives them. */
class ImageStyleTest {
    @Test
    fun the_corners_are_the_radius_tokens() {
        assertEquals(RoundedCornerShape(GatunoRadius.md), ImageCorners.Medium.shape)
        assertEquals(RoundedCornerShape(GatunoRadius.lg), ImageCorners.Large.shape)
        assertEquals(RoundedCornerShape(GatunoRadius.pill), ImageCorners.Circle.shape)
    }

    @Test
    fun the_presets_are_the_slots_of_the_design() {
        assertEquals(ImageStyle(DpSize(160.dp, 240.dp), ImageCorners.Medium, ImageErrorLabel.Shown), ImageStyle.Slot)
        assertEquals(ImageStyle(DpSize(200.dp, 300.dp), ImageCorners.Large, ImageErrorLabel.Shown), ImageStyle.Cover)
        assertEquals(ImageStyle(DpSize(70.dp, 100.dp), ImageCorners.Large, ImageErrorLabel.Hidden), ImageStyle.RowCover)
    }

    @Test
    fun an_avatar_is_a_circle_of_its_size_with_no_label() {
        val sides = AvatarSize.entries.map { ImageStyle.avatar(it) }

        assertEquals(listOf(24.dp, 48.dp, 56.dp, 96.dp).map { DpSize(it, it) }, sides.map { it.size })
        assertEquals(setOf(ImageCorners.Circle), sides.map { it.corners }.toSet())
        assertEquals(setOf(ImageErrorLabel.Hidden), sides.map { it.errorLabel }.toSet())
    }

    @Test
    fun a_sized_slot_shows_the_label_only_when_both_sides_have_room() {
        fun label(
            width: Dp,
            height: Dp,
        ) = ImageStyle.sized(DpSize(width, height), ImageCorners.Large).errorLabel

        assertEquals(ImageErrorLabel.Shown, label(96.dp, 96.dp))
        assertEquals(ImageErrorLabel.Shown, label(180.dp, 270.dp))
        assertEquals(ImageErrorLabel.Hidden, label(95.dp, 240.dp))
        assertEquals(ImageErrorLabel.Hidden, label(240.dp, 95.dp))
        assertEquals(ImageErrorLabel.Shown, label(Dp.Unspecified, 120.dp))
        assertEquals(ImageErrorLabel.Shown, ImageStyle.sized(DpSize.Unspecified, ImageCorners.Large).errorLabel)
    }
}
