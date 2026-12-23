package com.gatuno.designsystem.image

import android.content.Context
import coil3.ImageLoader
import com.gatuno.testing.fakes.pictureFile
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

/** Writes a picture named [name] in [directory] and answers its path, as the core would. */
internal fun storedPicture(
    directory: File,
    name: String = "picture",
): String = pictureFile(directory, name).path

/**
 * The loader of the atom over [paths], as [imageLoaderBuilder] builds it, except that it fetches
 * and decodes in the coroutine that asked instead of on `Dispatchers.IO`: a test then decides
 * when each step runs.
 */
internal fun testImageLoader(
    context: Context,
    paths: ImagePaths,
): ImageLoader = imageLoaderBuilder(context, paths).coroutineContext(EmptyCoroutineContext).build()
