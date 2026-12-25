package com.gatuno.designsystem.components.molecules.book

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.components.atoms.AppImage
import com.gatuno.designsystem.components.atoms.ImageErrorPlaceholder
import com.gatuno.designsystem.components.atoms.ImageStyle

/**
 * The cover of a book: the picture of [cover] through the image atom, with the picture of
 * [blurhash] while it loads. A book with no [cover] shows the placeholder tile at once, and so
 * does a cover that fails to load. [style] gives the size and the corners; leave a side of its
 * size unspecified to let the modifier size it.
 *
 * The cover is decorative: the molecule that holds it says the title, so it is left out of
 * semantics.
 */
@Composable
fun BookCover(
    cover: ImageResource?,
    style: ImageStyle,
    modifier: Modifier = Modifier,
    blurhash: String? = null,
) {
    if (cover == null) {
        Box(modifier.size(style.size).clip(style.corners.shape)) {
            ImageErrorPlaceholder(style, Modifier.matchParentSize())
        }
    } else {
        AppImage(cover, style, contentDescription = null, modifier = modifier, blurhash = blurhash)
    }
}
