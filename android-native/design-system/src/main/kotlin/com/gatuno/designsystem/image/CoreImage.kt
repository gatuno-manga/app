package com.gatuno.designsystem.image

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.ContentScale
import coil3.compose.AsyncImage
import coil3.compose.AsyncImagePainter
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource

/**
 * The picture of [resource], cropped to fill the slot, which every image atom draws through. It
 * draws nothing until the picture is there and is left out of semantics. [onState] is told each
 * state of its request.
 *
 * When the core failed to give the file, it asks the core whether and when to ask again
 * ([ImagePaths.mayAskAgain]) and makes the request once more each time the core says so: an image
 * that failed offline shows after the reconnection (#865). A request made again passes through
 * `Loading` like the first, so an atom that shows a failure keeps it until `Success`. An image that
 * leaves the composition waits for nothing, and one that loaded, or whose file does not decode,
 * is not asked for again.
 *
 * [model] is what Coil loads, for a request of [resource] with options of its own.
 */
@Composable
internal fun CoreImage(
    resource: ImageResource,
    modifier: Modifier = Modifier,
    model: Any = resource,
    onState: (AsyncImagePainter.State) -> Unit = {},
) {
    val loader = currentImageLoader()
    var request by remember(resource, loader) { mutableIntStateOf(0) }
    var failure by remember(resource, loader) { mutableStateOf<AsyncImagePainter.State.Error?>(null) }
    // A new key is a new request.
    key(request) {
        AsyncImage(
            model = model,
            contentDescription = null,
            imageLoader = loader,
            modifier = modifier,
            onState = {
                failure = it as? AsyncImagePainter.State.Error
                onState(it)
            },
            contentScale = ContentScale.Crop,
        )
    }
    LaunchedEffect(failure, loader) {
        // Any other failure is not the core's, such as a file that does not decode.
        val refusedByCore = failure?.result?.throwable is ImageException
        if (refusedByCore && loader.paths?.mayAskAgain(resource) == true) {
            failure = null
            request++
        }
    }
}
