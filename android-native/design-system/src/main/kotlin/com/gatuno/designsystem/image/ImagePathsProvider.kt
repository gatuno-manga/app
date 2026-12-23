package com.gatuno.designsystem.image

import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import coil3.ImageLoader
import kotlinx.coroutines.Dispatchers
import kotlin.coroutines.CoroutineContext

/**
 * The image loader that [ImagePathsProvider] gives to the images under it; null where there is
 * none, and the images then use the loader of the process.
 */
internal val LocalImageLoader = staticCompositionLocalOf<ImageLoader?> { null }

/** The loader an image draws with: the one provided above it, or else the one of the process. */
@Composable
internal fun currentImageLoader(): ImageLoader {
    val provided = LocalImageLoader.current
    if (provided != null) return provided
    val context = LocalContext.current
    return remember(context) { ProcessImageLoader.of(context) }
}

/**
 * Makes every `AppImage` in [content] ask [paths] for its file, in place of the `Core` of the
 * process. The app does not need it: without a provider an image reaches `Core` through the
 * accessor. It is for a test, which cannot load the Rust library and answers the paths itself.
 *
 * The file is opened and decoded in [fetchContext]. A test passes `EmptyCoroutineContext`, so
 * that both run in the coroutine of the composition and the test rule sees them finish; the
 * default never blocks the main thread.
 *
 * The images under one provider share a loader with its own memory cache and no disk cache; it
 * is shut down when the provider leaves the composition.
 */
@Composable
fun ImagePathsProvider(
    paths: ImagePaths,
    fetchContext: CoroutineContext = Dispatchers.IO,
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current.applicationContext
    val loader =
        remember(paths, fetchContext, context) {
            imageLoaderBuilder(context, paths)
                .fetcherCoroutineContext(fetchContext)
                .decoderCoroutineContext(fetchContext)
                .build()
        }
    DisposableEffect(loader) { onDispose { loader.shutdown() } }
    CompositionLocalProvider(LocalImageLoader provides loader, content = content)
}
