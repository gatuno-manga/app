package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.min
import coil3.compose.AsyncImagePainter
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.image.CoreImage
import com.gatuno.designsystem.image.currentImageLoader

/** The height of the slot of an image whose size is not known yet. */
private val PendingHeight = 190.dp

/**
 * What the caller of [AppFlowImage] keeps of one image. A lazy list drops an image that leaves the
 * screen and draws it anew when it comes back: so that the slot does not shrink and grow again
 * then, the caller keeps the size in pixels that [onShape] told it and gives it back as [shape].
 * [onSettle] is told when the image is there or failed, with the failure.
 */
data class FlowImageSlot(
    val shape: IntSize? = null,
    val onShape: (IntSize) -> Unit = {},
    val onSettle: (Throwable?) -> Unit = {},
)

/**
 * An image in a flow of text: the whole picture, as wide as the room and never wider than its own
 * pixels, read as dp. Until it is there, and when it cannot be had, its slot is 190 dp tall with the
 * placeholder or the error tile of [AppImage]; once it is there the slot takes its shape, so the
 * content around it moves once.
 */
@Composable
fun AppFlowImage(
    resource: ImageResource,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    slot: FlowImageSlot = FlowImageSlot(),
) {
    val loader = currentImageLoader()
    var phase by remember(resource, loader) { mutableStateOf(ImagePhase.Loading) }
    val kept by rememberUpdatedState(slot)
    val described = Modifier.described(contentDescription, stateOf(phase))
    BoxWithConstraints(modifier.fillMaxWidth(), Alignment.TopCenter) {
        Box(shaped(slot.shape, maxWidth).clip(ImageCorners.Medium.shape).then(described)) {
            Placeholder(phase, Modifier.matchParentSize())
            CoreImage(resource, Modifier.matchParentSize(), onState = { state ->
                phase = phase.next(state)
                kept.tell(state)
            })
        }
    }
}

/** The size of the slot in [room]: [shape] once it is known. */
private fun shaped(
    shape: IntSize?,
    room: Dp,
): Modifier =
    if (shape == null) {
        Modifier.fillMaxWidth().height(PendingHeight)
    } else {
        Modifier.width(min(room, shape.width.dp)).aspectRatio(shape.width.toFloat() / shape.height)
    }

@Composable
private fun Placeholder(
    phase: ImagePhase,
    modifier: Modifier = Modifier,
) {
    when (phase) {
        ImagePhase.Loading -> ImageLoadingPlaceholder(null, modifier)
        ImagePhase.Failed -> ImageErrorPlaceholder(failedStyle(), modifier)
        ImagePhase.Loaded -> Unit
    }
}

private fun FlowImageSlot.tell(state: AsyncImagePainter.State) {
    if (state is AsyncImagePainter.State.Success) {
        val picture = state.result.image
        if (picture.width > 0 && picture.height > 0) onShape(IntSize(picture.width, picture.height))
        onSettle(null)
    }
    if (state is AsyncImagePainter.State.Error) onSettle(state.result.throwable)
}

private fun failedStyle() = ImageStyle(DpSize.Unspecified, ImageCorners.Medium, ImageErrorLabel.Shown)
