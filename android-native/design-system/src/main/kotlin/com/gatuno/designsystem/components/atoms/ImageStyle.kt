package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Immutable
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import com.gatuno.designsystem.theme.GatunoRadius

/** The corners of an image slot, each bound to a radius token. */
enum class ImageCorners(
    internal val shape: Shape,
) {
    /** `radius/md`, the image slot of the base components. */
    Medium(RoundedCornerShape(GatunoRadius.md)),

    /** `radius/lg`, a book cover. */
    Large(RoundedCornerShape(GatunoRadius.lg)),

    /** `radius/pill`, which makes a square slot a circle: an avatar. */
    Circle(RoundedCornerShape(GatunoRadius.pill)),
}

/** Whether the error tile of an image says "Image unavailable" under its glyph. */
enum class ImageErrorLabel {
    /** The glyph and the label. */
    Shown,

    /** The glyph alone, for a slot the label does not fit in. */
    Hidden,
}

/** The sizes of an avatar picture. */
enum class AvatarSize(
    internal val side: Dp,
) {
    /** 24 dp, the top bar action. */
    Small(24.dp),

    /** 48 dp. */
    Medium(48.dp),

    /** 56 dp, the profile card. */
    Large(56.dp),

    /** 96 dp, the profile header. */
    ExtraLarge(96.dp),
}

/** Below this side, in either direction, the error tile has no room for its label. */
private val LabelMinSide = 96.dp

/**
 * How an image slot is drawn: its [size], its [corners] and whether its error tile carries the
 * label. The picture, the placeholders, the outline of the error tile and the clip all follow it.
 *
 * Use a preset where the design has one ([Slot], [Cover], [RowCover], [avatar]); [sized] is for a
 * slot whose size the layout decides, such as a grid cell. A [size] with an unspecified side
 * leaves that side to the modifier of the atom.
 */
@Immutable
data class ImageStyle(
    val size: DpSize,
    val corners: ImageCorners,
    val errorLabel: ImageErrorLabel,
) {
    companion object {
        /** `App/Atom/Imagem/Placeholder`: 160 by 240 dp, `radius/md`. */
        val Slot = ImageStyle(DpSize(160.dp, 240.dp), ImageCorners.Medium, ImageErrorLabel.Shown)

        /** `Core/Atom/Livro/Capa`: 200 by 300 dp, `radius/lg`. */
        val Cover = ImageStyle(DpSize(200.dp, 300.dp), ImageCorners.Large, ImageErrorLabel.Shown)

        /** The cover of the list row of `Core/Molecule/Livro/Card`: 70 by 100 dp, no label. */
        val RowCover = ImageStyle(DpSize(70.dp, 100.dp), ImageCorners.Large, ImageErrorLabel.Hidden)

        /** The picture of `Core/Atom/Avatar/Perfil`: a circle of [size], no label. */
        fun avatar(size: AvatarSize): ImageStyle =
            ImageStyle(DpSize(size.side, size.side), ImageCorners.Circle, ImageErrorLabel.Hidden)

        /**
         * A slot of [size] with [corners]. The label of its error tile shows only when both sides
         * are at least 96 dp; an unspecified side counts as wide enough.
         */
        fun sized(
            size: DpSize,
            corners: ImageCorners,
        ): ImageStyle {
            val fits = !size.isSpecified || (roomy(size.width) && roomy(size.height))
            return ImageStyle(size, corners, if (fits) ImageErrorLabel.Shown else ImageErrorLabel.Hidden)
        }

        private fun roomy(side: Dp): Boolean = !side.isSpecified || side >= LabelMinSide
    }
}
