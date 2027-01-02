package com.gatuno.designsystem.image

import android.content.Context
import coil3.Extras
import coil3.ImageLoader
import com.gatuno.core.start.awaitCore

/** Where an image loader keeps the paths it was built over. */
private val PathsKey = Extras.Key<ImagePaths?>(default = null)

/** The paths this loader was built over, or null when [imageLoaderBuilder] did not build it. */
internal val ImageLoader.paths: ImagePaths?
    get() = defaults.extras[PathsKey]

/**
 * The builder of the image loader of the atom over [paths]. Its only fetchers are
 * [RustImageFetcher] and [PageTileFetcher], which read files the core stored, and Coil's network
 * artifact is not a dependency, so it cannot open a connection. Coil's disk cache is off: the
 * cache of the core is the only one on disk, so the wipe of a server change leaves no image
 * behind. See [ImageResourceKeyer] for the memory cache.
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
            add(PageTileFetcher.Factory())
            add(PageTileKeyer)
        }.apply { extras[PathsKey] = paths }

/**
 * One image loader, built over the paths of [paths] on the first call and answered to every
 * later one. It is built with the application context, so it holds no Activity.
 */
internal class SingleImageLoader(
    private val paths: (Context) -> ImagePaths,
) {
    private var loader: ImageLoader? = null

    @Synchronized
    fun of(context: Context): ImageLoader {
        val application = context.applicationContext
        return loader ?: imageLoaderBuilder(application, paths(application)).build().also { loader = it }
    }
}

/**
 * The one image loader of the process, over the one `Core` of the process. It is made on the
 * first image and lives as long as the process, like `Core` does.
 */
internal val ProcessImageLoader = SingleImageLoader { application -> CoreImagePaths { awaitCore(application) } }
