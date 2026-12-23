package com.gatuno.designsystem.image

import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.FakeImages
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import okio.FileSystem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The paths over `FakeCore`: the binding the fetcher calls is `Images.path`, and only that. */
@OptIn(ExperimentalCoroutinesApi::class)
class CoreImagePathsTest {
    /** The `images` object of a core whose path request is [answer]. */
    private class ScriptedImages(
        private val answer: suspend (ImageResource) -> String,
    ) : FakeImages() {
        val asked = mutableListOf<ImageResource>()

        override suspend fun `path`(`resource`: ImageResource): String {
            asked += `resource`
            return answer(`resource`)
        }
    }

    private fun over(images: ScriptedImages): CoreImagePaths {
        val core = FakeCore().also { it.images = images }
        return CoreImagePaths { CoreInit.Ready(core) }
    }

    @Test
    fun it_answers_the_path_that_the_images_object_of_the_core_answers() =
        runTest {
            val images = ScriptedImages { "/covers/7" }

            assertEquals("/covers/7", over(images).path(COVER))
            assertEquals(listOf<ImageResource>(COVER), images.asked)
        }

    @Test
    fun a_typed_failure_of_the_core_is_thrown_as_it_is() =
        runTest {
            val typed = ImageException.TooLarge()
            val paths = over(ScriptedImages { throw typed })

            try {
                paths.path(COVER)
                fail("it did not fail")
            } catch (failure: ImageException) {
                assertSame(typed, failure)
            }
        }

    @Test
    fun a_core_that_could_not_be_built_fails_with_the_init_error() =
        runTest {
            val cause = InitException.StorageUnavailable()
            val paths = CoreImagePaths { CoreInit.Failed(cause) }

            try {
                paths.path(COVER)
                fail("it did not fail")
            } catch (failure: InitException) {
                assertSame(cause, failure)
            }
        }

    @Test
    fun cancelling_the_fetcher_cancels_the_call_into_the_core() =
        runTest {
            var cancelled = false
            val images =
                ScriptedImages {
                    try {
                        awaitCancellation()
                    } catch (cancellation: CancellationException) {
                        cancelled = true
                        throw cancellation
                    }
                }
            val fetch = launch { RustImageFetcher(COVER, over(images), FileSystem.SYSTEM).fetch() }
            runCurrent()
            assertEquals(1, images.asked.size)

            fetch.cancelAndJoin()

            assertTrue(cancelled)
            assertEquals(1, images.asked.size)
        }
}
