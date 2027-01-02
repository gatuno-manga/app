package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImagePainter
import coil3.compose.LocalPlatformContext
import coil3.request.ImageRequest
import coil3.size.Scale
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.image.CoreImage

/** The layer blur of `bg-image` in `Core/Organism/Home/Destaque`, as a Compose radius. */
private val BlurRadius = 32.dp
private const val PICTURE_ALPHA = 0.7f

/** The shorter side of the decoded picture, in px: the blur leaves nothing a larger one would show. */
internal const val BACKDROP_PX = 128

/** Keeps the small picture apart in the memory cache from the cover of the same book. */
private const val CACHE_EXTRA = "backdrop"

/**
 * The blurred picture of [resource] behind a hero (`bg-image` of `Core/Organism/Home/Destaque`).
 * It is decoration only: while it loads, or when it cannot be loaded, it draws nothing and the
 * colour under it shows; it loads again as [AppImage] does. It is not in the semantics tree. It is
 * decoded small, not at the size of the hero. [onShow] is told whether there is a picture, for a screen
 * that draws something over it.
 */
@Composable
fun BackdropImage(
    resource: ImageResource,
    modifier: Modifier = Modifier,
    onShow: (Boolean) -> Unit = {},
) {
    val context = LocalPlatformContext.current
    val request =
        remember(context, resource) {
            ImageRequest
                .Builder(context)
                .data(resource)
                .size(BACKDROP_PX)
                .scale(Scale.FILL)
                .memoryCacheKeyExtra(CACHE_EXTRA, BACKDROP_PX.toString())
                .build()
        }
    CoreImage(
        resource = resource,
        modifier = modifier.blur(BlurRadius).alpha(PICTURE_ALPHA),
        model = request,
        onState = { onShow(it is AsyncImagePainter.State.Success) },
    )
}
