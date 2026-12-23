package com.gatuno.designsystem.image

import android.content.Context
import coil3.ImageLoader
import java.io.File
import java.util.Base64
import kotlin.coroutines.EmptyCoroutineContext

/** A PNG of one pixel. */
private const val PNG =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg=="

/** Writes a picture named [name] in [directory] and answers its path, as the core would. */
internal fun storedPicture(
    directory: File,
    name: String = "picture",
): String = File(directory, name).apply { writeBytes(Base64.getDecoder().decode(PNG)) }.path

/**
 * The loader of the atom over [paths], as [imageLoaderBuilder] builds it, except that it fetches
 * and decodes in the coroutine that asked instead of on `Dispatchers.IO`: a test then decides
 * when each step runs.
 */
internal fun testImageLoader(
    context: Context,
    paths: ImagePaths,
): ImageLoader = imageLoaderBuilder(context, paths).coroutineContext(EmptyCoroutineContext).build()
