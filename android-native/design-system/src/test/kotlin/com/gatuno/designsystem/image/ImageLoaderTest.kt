package com.gatuno.designsystem.image

import android.content.Context
import android.os.Looper
import androidx.test.core.app.ApplicationProvider
import coil3.decode.DataSource
import coil3.request.ErrorResult
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf

/** The image loader as Coil runs it: the fetcher, the caches and the cancel of a request. */
@RunWith(RobolectricTestRunner::class)
class ImageLoaderTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun request(resource: ImageResource = COVER) = ImageRequest.Builder(context).data(resource).build()

    @Test
    fun it_has_no_disk_cache() {
        assertNull(imageLoaderBuilder(context, ScriptedImagePaths()).build().diskCache)
    }

    @Test
    fun it_decodes_the_file_whose_path_the_core_answers() =
        runTest {
            val paths = ScriptedImagePaths({ storedPicture(folder.root) })

            val result = testImageLoader(context, paths).execute(request())

            assertTrue(result.toString(), result is SuccessResult)
            assertEquals(DataSource.DISK, (result as SuccessResult).dataSource)
            assertEquals(listOf<ImageResource>(COVER), paths.asked)
        }

    @Test
    fun a_typed_failure_fails_the_request_and_is_not_asked_again() =
        runTest {
            val paths = ScriptedImagePaths({ throw ImageException.NotAnImage() }, { storedPicture(folder.root) })

            val result = testImageLoader(context, paths).execute(request())

            // Not the same object: the coroutines of a test copy a failure to add their stack.
            assertTrue(result.toString(), (result as ErrorResult).throwable is ImageException.NotAnImage)
            assertEquals(1, paths.asked.size)
        }

    @Test
    fun a_file_that_is_gone_twice_fails_the_request() =
        runTest {
            val gone = folder.root.resolve("gone").path
            val paths = ScriptedImagePaths({ gone }, { gone }, { storedPicture(folder.root) })

            val result = testImageLoader(context, paths).execute(request())

            assertTrue(result.toString(), (result as ErrorResult).throwable is MissingImageFileException)
            assertEquals(2, paths.asked.size)
        }

    @Test
    fun cancelling_the_request_cancels_the_call() {
        val waiting = WaitingAnswer()
        val paths = ScriptedImagePaths(waiting::await)
        val running = testImageLoader(context, paths).enqueue(request())
        shadowOf(Looper.getMainLooper()).idle()
        assertEquals(1, paths.asked.size)
        assertFalse(waiting.cancelled)

        try {
            running.dispose()
            shadowOf(Looper.getMainLooper()).idle()

            assertTrue(waiting.cancelled)
            assertEquals(1, paths.asked.size)
        } finally {
            waiting.release(storedPicture(folder.root))
        }
    }

    @Test
    fun the_single_loader_is_built_once_over_the_application_and_asks_its_paths() =
        runTest {
            val paths = ScriptedImagePaths({ storedPicture(folder.root) })
            val built = mutableListOf<Context>()
            val single =
                SingleImageLoader {
                    built += it
                    paths
                }

            val loader = single.of(context)

            assertSame(loader, single.of(context))
            assertEquals(listOf(context.applicationContext), built)
            assertNull(loader.diskCache)
            assertTrue(loader.execute(request()) is SuccessResult)
            assertEquals(listOf<ImageResource>(COVER), paths.asked)
        }

    @Test
    fun the_loader_of_the_process_is_one_loader_with_no_disk_cache() {
        val loader = ProcessImageLoader.of(context)

        assertSame(loader, ProcessImageLoader.of(context))
        assertNull(loader.diskCache)
    }

    @Test
    fun a_loaded_image_is_kept_in_memory_under_its_resource() =
        runTest {
            val paths = ScriptedImagePaths({ storedPicture(folder.root) })
            val loader = testImageLoader(context, paths)
            loader.execute(request())

            val again = loader.execute(request())

            assertEquals(DataSource.MEMORY_CACHE, (again as SuccessResult).dataSource)
            assertEquals(1, paths.asked.size)
        }

    @Test
    fun a_cover_whose_source_changed_is_asked_for_again() =
        runTest {
            val paths = ScriptedImagePaths({ storedPicture(folder.root) }, { storedPicture(folder.root, "moved") })
            val loader = testImageLoader(context, paths)
            val moved = COVER.copy(source = "/covers/two.jpg")
            loader.execute(request())

            val result = loader.execute(request(moved))

            assertEquals(DataSource.DISK, (result as SuccessResult).dataSource)
            assertEquals(listOf<ImageResource>(COVER, moved), paths.asked)
        }

    @Test
    fun a_failure_is_not_kept_so_the_next_request_asks_again() =
        runTest {
            val paths = ScriptedImagePaths({ throw ImageException.Unreachable() }, { storedPicture(folder.root) })
            val loader = testImageLoader(context, paths)
            assertTrue(loader.execute(request()) is ErrorResult)

            val result = loader.execute(request())

            assertTrue(result.toString(), result is SuccessResult)
            assertEquals(2, paths.asked.size)
        }

    @Test
    fun the_memory_of_one_loader_answers_nothing_for_another() =
        runTest {
            // A loader belongs to one core, and so to one server: what it holds in memory for a
            // resource must not show for the same resource of another.
            testImageLoader(context, ScriptedImagePaths({ storedPicture(folder.root) })).execute(request())
            val other = ScriptedImagePaths({ storedPicture(folder.root, "other") })

            val result = testImageLoader(context, other).execute(request())

            assertEquals(DataSource.DISK, (result as SuccessResult).dataSource)
            assertEquals(1, other.asked.size)
        }
}
