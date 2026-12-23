package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.DpSize
import coil3.ImageLoader
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.R
import com.gatuno.designsystem.image.ProcessImageLoader
import com.gatuno.designsystem.theme.GatunoRadius

private val SlotShape = RoundedCornerShape(GatunoRadius.md)

/** What the image atom draws: plain data, and no view model. */
internal data class ImageSlot(
    val resource: ImageResource,
    val size: DpSize,
    val contentDescription: String?,
    val blurhash: String? = null,
)

/** Where the request of an image is. */
internal enum class ImagePhase {
    Loading,
    Loaded,
    Failed,
}

/**
 * An image of the server: a cover, an avatar, a banner. The Rust core downloads and stores it,
 * and the atom decodes the stored file; it opens no connection itself.
 *
 * While the image loads, the picture of [blurhash] shows, or a plain placeholder when there is
 * none. An image that cannot be loaded, whatever the reason, shows the error placeholder and is
 * not asked for again until [resource] changes.
 *
 * The slot is [size] with `radius/md` corners and the picture is cropped to fill it. A [size]
 * with an unspecified side leaves that side to [modifier].
 *
 * [contentDescription] says what the picture shows; the loading and the error state are added to
 * it for a screen reader. Pass null for a decorative image, or one that a text beside it already
 * names: it is then left out of semantics in every state.
 */
@Composable
fun AppImage(
    resource: ImageResource,
    size: DpSize,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    blurhash: String? = null,
) {
    val context = LocalContext.current
    val loader = remember(context) { ProcessImageLoader.of(context) }
    AppImage(ImageSlot(resource, size, contentDescription, blurhash), loader, modifier)
}

/** The atom over [loader], so a test draws it with a loader whose paths it answers itself. */
@Composable
internal fun AppImage(
    slot: ImageSlot,
    loader: ImageLoader,
    modifier: Modifier = Modifier,
) {
    var phase by remember(slot.resource, loader) { mutableStateOf(ImagePhase.Loading) }
    val described = Modifier.described(slot.contentDescription, stateOf(phase))
    Box(modifier = modifier.size(slot.size).clip(SlotShape).then(described)) {
        when (phase) {
            ImagePhase.Loading -> ImageLoadingPlaceholder(slot.blurhash, Modifier.matchParentSize())
            ImagePhase.Failed -> ImageErrorPlaceholder(SlotShape, Modifier.matchParentSize())
            ImagePhase.Loaded -> Unit
        }
        AsyncImage(
            model = slot.resource,
            // The slot carries the description, so that it is there in every phase.
            contentDescription = null,
            imageLoader = loader,
            modifier = Modifier.matchParentSize(),
            onState = { phase = phaseOf(it) },
            contentScale = ContentScale.Crop,
        )
    }
}

private fun phaseOf(state: AsyncImagePainter.State): ImagePhase =
    when (state) {
        is AsyncImagePainter.State.Success -> ImagePhase.Loaded
        is AsyncImagePainter.State.Error -> ImagePhase.Failed
        is AsyncImagePainter.State.Empty, is AsyncImagePainter.State.Loading -> ImagePhase.Loading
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
