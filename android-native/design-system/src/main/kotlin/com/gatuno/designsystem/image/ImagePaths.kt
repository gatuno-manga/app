package com.gatuno.designsystem.image

import com.gatuno.core.ffi.Core
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit

/**
 * Where the image fetcher asks for the file of an image. It is the one seam between Coil and the
 * Rust core, so a JVM test, which cannot load the Rust library, answers in its place: see
 * [ImagePathsProvider].
 */
fun interface ImagePaths {
    /**
     * The path of the stored file of [resource], downloaded first when it is not stored. No image
     * bytes are answered. Cancelling the call cancels the request behind it.
     *
     * @throws ImageException when there is no file: too large, not an image, unreachable, a miss,
     * or a core that refuses every command.
     * @throws InitException when the core could not be built.
     */
    suspend fun path(resource: ImageResource): String

    /**
     * Waits until [resource], which [path] just failed for with an [ImageException], may be asked
     * for again, and answers true then. False when it is not to be asked for again. When that is,
     * and how often, is the decision of the core. Cancelling the call ends the wait.
     */
    suspend fun mayAskAgain(resource: ImageResource): Boolean = false
}

/**
 * [ImagePaths] over the path request of the Rust core (`crates/ffi/src/images.rs`), reached
 * through [core], the accessor of the process.
 *
 * It suspends on the generated `suspend fun` in the caller's own coroutine and starts none, so a
 * cancelled caller cancels the call, which drops the Rust future and stops a download that no
 * other caller waits for.
 */
internal class CoreImagePaths(
    private val core: suspend () -> CoreInit,
) : ImagePaths {
    override suspend fun path(resource: ImageResource): String =
        when (val init = core()) {
            is CoreInit.Ready -> init.core.images().path(resource)
            is CoreInit.Failed -> throw init.error
        }

    override suspend fun mayAskAgain(resource: ImageResource): Boolean =
        when (val init = core()) {
            is CoreInit.Ready -> init.core.images().mayAskAgain(resource)
            is CoreInit.Failed -> false
        }
}

/**
 * [ImagePaths] over the path request of [core]. A test passes its `FakeCore`, whose `images` it
 * scripts, to [ImagePathsProvider] through this.
 */
fun imagePathsOf(core: Core): ImagePaths = CoreImagePaths { CoreInit.Ready(core) }
