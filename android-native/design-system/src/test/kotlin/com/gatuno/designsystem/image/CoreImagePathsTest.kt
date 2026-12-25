package com.gatuno.designsystem.image

import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.core.ffi.InitException
import com.gatuno.core.start.CoreInit
import com.gatuno.testing.FakeCore
import com.gatuno.testing.fakes.ScriptedImages
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import okio.FileSystem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The paths over `FakeCore`: the binding the fetcher calls is `Images.path`, and only that. */
@OptIn(ExperimentalCoroutinesApi::class)
class CoreImagePathsTest {
    private val images = ScriptedImages()
    private val core = FakeCore().also { it.images = images }
    private val paths = CoreImagePaths { CoreInit.Ready(core) }

    @Test
    fun it_answers_the_path_that_the_images_object_of_the_core_answers() =
        runTest {
            images.answer(COVER) { "/covers/7" }

            assertEquals("/covers/7", paths.path(COVER))
            assertEquals(listOf<ImageResource>(COVER), images.asked)
        }

    @Test
    fun the_paths_of_a_core_answer_what_its_images_object_answers() =
        runTest {
            images.answer(COVER) { "/covers/7" }

            assertEquals("/covers/7", imagePathsOf(core).path(COVER))
            assertEquals(listOf<ImageResource>(COVER), images.asked)
        }

    @Test
    fun whether_an_image_is_asked_again_is_what_the_images_object_says() =
        runTest {
            images.askAgain = { it == COVER }

            assertTrue(paths.mayAskAgain(COVER))
            assertFalse(paths.mayAskAgain(ImageResource.Url("/avatars/7.png")))
            assertTrue(imagePathsOf(core).mayAskAgain(COVER))
            assertFalse(CoreImagePaths { CoreInit.Failed(InitException.StorageUnavailable()) }.mayAskAgain(COVER))
        }

    @Test
    fun a_typed_failure_of_the_core_is_thrown_as_it_is() =
        runTest {
            val typed = ImageException.TooLarge()
            images.answer(COVER) { throw typed }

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
            val failed = CoreImagePaths { CoreInit.Failed(cause) }

            try {
                failed.path(COVER)
                fail("it did not fail")
            } catch (failure: InitException) {
                assertSame(cause, failure)
            }
        }

    @Test
    fun cancelling_the_fetcher_cancels_the_call_into_the_core() =
        runTest {
            val waiting = WaitingAnswer()
            images.answer(COVER, waiting::await)
            val fetch = launch { RustImageFetcher(COVER, paths, FileSystem.SYSTEM).fetch() }
            runCurrent()
            assertEquals(1, images.asked.size)
            assertFalse(waiting.cancelled)

            try {
                fetch.cancel()
                runCurrent()

                assertTrue(waiting.cancelled)
                assertTrue(fetch.isCompleted)
                assertEquals(1, images.asked.size)
            } finally {
                // A call that was not cancelled ends here, so the test fails instead of waiting.
                waiting.release("/covers/7")
            }
        }
}
