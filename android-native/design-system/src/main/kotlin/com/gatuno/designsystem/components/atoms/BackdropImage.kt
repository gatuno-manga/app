package com.gatuno.designsystem.components.atoms

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.image.currentImageLoader

/** The layer blur of `bg-image` in `Core/Organism/Home/Destaque`, as a Compose radius. */
private val BlurRadius = 32.dp
private const val PICTURE_ALPHA = 0.7f

/**
 * The blurred picture of [resource] behind a hero (`bg-image` of `Core/Organism/Home/Destaque`).
 * It is decoration only: while it loads, or when it cannot be loaded, it draws nothing and the
 * colour under it shows. It is not in the semantics tree.
 */
@Composable
fun BackdropImage(
    resource: ImageResource,
    modifier: Modifier = Modifier,
) {
    AsyncImage(
        model = resource,
        contentDescription = null,
        imageLoader = currentImageLoader(),
        modifier = modifier.blur(BlurRadius).alpha(PICTURE_ALPHA),
        contentScale = ContentScale.Crop,
    )
}
