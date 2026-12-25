package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import coil3.compose.AsyncImagePainter
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.image.CoreImage
import com.gatuno.designsystem.image.currentImageLoader

/**
 * An image of the server that may be missing, for a slot with a picture of its own to show then: a
 * profile photo or a banner. [AppImage] says "Image unavailable" in that case; this draws
 * [fallback]. The picture is cropped to fill the slot, which the caller sizes, clips and paints:
 * its colour is what shows while the image loads.
 *
 * [fallback] shows when [resource] is null or cannot be loaded, and stays while an image that got
 * no answer loads again (see [AppImage]), until the picture is there. The picture is left out of
 * semantics in every state, so the slot carries the name when it needs one.
 */
@Composable
fun FallbackImage(
    resource: ImageResource?,
    modifier: Modifier = Modifier,
    fallback: @Composable () -> Unit = {},
) {
    val loader = currentImageLoader()
    var failed by remember(resource, loader) { mutableStateOf(false) }
    Box(modifier, contentAlignment = Alignment.Center) {
        if (resource == null || failed) fallback()
        if (resource != null) {
            CoreImage(
                resource,
                Modifier.matchParentSize(),
                onState = {
                    if (it is AsyncImagePainter.State.Error) failed = true
                    if (it is AsyncImagePainter.State.Success) failed = false
                },
            )
        }
    }
}
