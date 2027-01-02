package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntSize
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import coil3.request.ImageRequest
import coil3.size.Precision
import coil3.size.Scale
import com.gatuno.designsystem.image.PageTile
import com.gatuno.designsystem.image.currentImageLoader

/** The test tag of the picture of a page tile that has its pixels. */
const val PAGE_PICTURE_TAG = "page-picture"

/**
 * The picture of [tile], stretched over the slot, decoded to [decoded] pixels. Until it is there
 * the slot shows [placeholder]. It says nothing to a screen reader (`READ-G8`). [onFail] is told
 * the failure of the request.
 */
@Composable
fun PageTileImage(
    tile: PageTile,
    decoded: IntSize,
    onFail: (Throwable) -> Unit,
    modifier: Modifier = Modifier,
    placeholder: @Composable () -> Unit = {},
) {
    val loader = currentImageLoader()
    var shown by remember(tile, loader) { mutableStateOf(false) }
    val request = requestOf(tile, decoded)
    Box(modifier) {
        if (!shown) placeholder()
        AsyncImage(
            model = request,
            contentDescription = null,
            imageLoader = loader,
            modifier = Modifier.matchParentSize().then(if (shown) Modifier.testTag(PAGE_PICTURE_TAG) else Modifier),
            contentScale = ContentScale.FillBounds,
            onState = {
                if (it is AsyncImagePainter.State.Success) shown = true
                if (it is AsyncImagePainter.State.Error) onFail(it.result.throwable)
            },
        )
    }
}

@Composable
private fun requestOf(
    tile: PageTile,
    decoded: IntSize,
): ImageRequest {
    val context = LocalContext.current
    return remember(tile, decoded) {
        ImageRequest
            .Builder(context)
            .data(tile)
            .size(decoded.width, decoded.height)
            .scale(Scale.FILL)
            .precision(Precision.INEXACT)
            .build()
    }
}

/**
 * What a page shows while it loads: the picture of [blurhash] stretched over the slot, or the
 * plain skeleton colour, with the loading indicator in the middle of its first [indicatorRoom]:
 * a page taller than the screen keeps it in view.
 */
@Composable
fun PageLoading(
    blurhash: String?,
    indicatorRoom: Dp,
    modifier: Modifier = Modifier,
) {
    Box(modifier) {
        ImageLoadingPlaceholder(blurhash, Modifier.matchParentSize(), indicator = false)
        Box(Modifier.fillMaxWidth().height(indicatorRoom), Alignment.Center) {
            LoadingIndicator(LoadingSize.Medium, label = LoadingLabel.Decorative)
        }
    }
}
