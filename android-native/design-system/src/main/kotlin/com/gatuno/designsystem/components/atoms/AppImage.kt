package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import coil3.compose.AsyncImagePainter
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.image.CoreImage
import com.gatuno.designsystem.image.currentImageLoader

/** Where the request of an image is. */
private enum class ImagePhase {
    Loading,
    Loaded,
    Failed,
}

/**
 * An image of the server: a cover, an avatar, a banner. The Rust core downloads and stores it,
 * and the atom decodes the stored file; it opens no connection itself. It takes plain data and
 * no view model.
 *
 * [style] is the size, the corners and the error tile of the slot; the picture is cropped to
 * fill it. While the image loads, the picture of [blurhash] shows, or a plain placeholder when
 * there is none. An image that cannot be loaded, whatever the reason, shows the error tile. One
 * that got no answer loads again when the core says that the server is back; the tile stays, and
 * nothing is said to a screen reader, until the picture is there. Any other is not asked for again
 * until [resource] changes.
 *
 * [contentDescription] says what the picture shows; the loading and the error state are added to
 * it for a screen reader. Pass null for a decorative image, or one that a text beside it already
 * names: it is then left out of semantics in every state.
 *
 * A test answers the image itself with `ImagePathsProvider`.
 */
@Composable
fun AppImage(
    resource: ImageResource,
    style: ImageStyle,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    blurhash: String? = null,
) {
    val loader = currentImageLoader()
    var phase by remember(resource, loader) { mutableStateOf(ImagePhase.Loading) }
    val described = Modifier.described(contentDescription, stateOf(phase))
    Box(modifier = modifier.size(style.size).clip(style.corners.shape).then(described)) {
        when (phase) {
            ImagePhase.Loading -> ImageLoadingPlaceholder(blurhash, Modifier.matchParentSize())
            ImagePhase.Failed -> ImageErrorPlaceholder(style, Modifier.matchParentSize())
            ImagePhase.Loaded -> Unit
        }
        // The slot carries the description, so that it is there in every phase.
        CoreImage(resource, Modifier.matchParentSize(), onState = { phase = phase.next(it) })
    }
}

/** The phase after [state]. A failed image that is asked for again stays failed until it loads. */
private fun ImagePhase.next(state: AsyncImagePainter.State): ImagePhase =
    when (state) {
        is AsyncImagePainter.State.Success -> ImagePhase.Loaded
        is AsyncImagePainter.State.Error -> ImagePhase.Failed

        is AsyncImagePainter.State.Empty, is AsyncImagePainter.State.Loading -> {
            if (this == ImagePhase.Failed) this else ImagePhase.Loading
        }
    }

/**
 * The semantics of the slot: an image named [description], with [state] as its state while there
 * is no picture. Without a description the slot adds nothing, and since every child of it is
 * left out too, the image is not in the semantics tree at all.
 */
private fun Modifier.described(
    description: String?,
    state: String?,
): Modifier =
    if (description == null) {
        this
    } else {
        semantics {
            contentDescription = description
            role = Role.Image
            if (state != null) stateDescription = state
        }
    }

/** What a screen reader says after the description while there is no picture. */
@Composable
private fun stateOf(phase: ImagePhase): String? =
    when (phase) {
        ImagePhase.Loading -> stringResource(R.string.common_loading)
        ImagePhase.Failed -> stringResource(R.string.common_image_unavailable)
        ImagePhase.Loaded -> null
    }
