package com.gatuno.designsystem.image

import android.content.Context
import coil3.ImageLoader
import com.gatuno.core.start.awaitCore

/**
 * The builder of the image loader of the atom over [paths]. Its only fetcher is
 * [RustImageFetcher], and Coil's network artifact is not a dependency, so it cannot open a
 * connection. Coil's disk cache is off: the Rust cache is the only one on disk, so the wipe of a
 * server change leaves no image behind. See [ImageResourceKeyer] for the memory cache.
 */
internal fun imageLoaderBuilder(
    context: Context,
    paths: ImagePaths,
): ImageLoader.Builder =
    ImageLoader
        .Builder(context)
        .diskCache { null }
        .components {
            add(RustImageFetcher.Factory(paths))
            add(ImageResourceKeyer)
        }

/**
 * The one image loader of the process, over the one `Core` of the process. It is made on the
 * first image and lives as long as the process, like `Core` does.
 */
internal object ProcessImageLoader {
    private var loader: ImageLoader? = null

    @Synchronized
    fun of(context: Context): ImageLoader {
        val application = context.applicationContext
        return loader
            ?: imageLoaderBuilder(application, CoreImagePaths { awaitCore(application) })
                .build()
                .also { loader = it }
    }
}
