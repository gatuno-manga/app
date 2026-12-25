package com.gatuno.features.profile

import android.content.ComponentName
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.MediaStore
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import java.io.File
import java.io.IOException
import kotlin.coroutines.EmptyCoroutineContext

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ProfileImagesTest {
    private val limits = ProfileImageLimits(64u, 85u)
    private val images get() = ProfileImages(appContext, io = EmptyCoroutineContext)

    @Before
    fun forget() = forgetProviderDirectories()

    @Test
    fun `cleaning deletes what an ended process left, but a photo only after a day`() =
        runBlocking {
            picture("left.jpg")
            val photo = picture("capture-awaited.jpg")

            images.clean()
            assertEquals(listOf(photo.name), imageFiles())

            photo.setLastModified(System.currentTimeMillis() - 25 * 60 * 60 * 1000)
            images.clean()
            assertEquals(emptyList<String>(), imageFiles())
        }

    @Test
    fun `the camera app loses its grant when it answered, used or not`() =
        runBlocking {
            val revoked = mutableListOf<Uri>()
            val context =
                object : ContextWrapper(appContext) {
                    override fun getApplicationContext(): Context = this

                    override fun revokeUriPermission(
                        uri: Uri,
                        modeFlags: Int,
                    ) {
                        revoked += uri
                    }
                }
            val images = ProfileImages(context, EmptyCoroutineContext)
            val used = checkNotNull(images.captureTarget())
            picture(used.name)
            images.reduced(PickedImage.Capture(used.name), limits) {
                assertEquals(used.uri, revoked.first())
                null
            }
            val cancelled = checkNotNull(images.captureTarget())
            images.delete(cancelled.name)

            assertEquals(setOf(used.uri, cancelled.uri), revoked.toSet())
        }

    @Test
    fun `a page that opens does not take the file another page uploads`() =
        runBlocking {
            images.reduced(PickedImage.Capture(picture("photo.jpg").name), limits) { file ->
                picture("left.jpg")
                images.clean()
                assertEquals(listOf(file.name), imageFiles())
                null
            }
            assertEquals(emptyList<String>(), imageFiles())
        }

    @Test
    fun `the photo of a capture goes when it was read and the copy when it was sent`() =
        runBlocking {
            val photo = picture("photo.jpg", width = 200)
            var during = emptyList<String>()

            val problem =
                images.reduced(PickedImage.Capture(photo.name), limits) { file ->
                    during = imageFiles()
                    assertEquals(imageDirectory, file.parentFile)
                    null
                }

            assertNull(problem)
            assertEquals(1, during.size)
            assertNotEquals(photo.name, during.single())
            assertEquals(emptyList<String>(), imageFiles())
        }

    @Test
    fun `nothing is left when sending fails, when it is cancelled and when the image is broken`() =
        runBlocking {
            assertThrows(IOException::class.java) {
                runBlocking {
                    images.reduced(PickedImage.Capture(picture("a.jpg").name), limits) { throw IOException() }
                }
            }
            assertEquals(emptyList<String>(), imageFiles())

            val sending = CompletableDeferred<Unit>()
            val job =
                launch {
                    images.reduced(PickedImage.Capture(picture("b.jpg").name), limits) {
                        sending.complete(Unit)
                        CompletableDeferred<ProfileUploadReason?>().await()
                    }
                }
            sending.await()
            job.cancelAndJoin()
            assertEquals(emptyList<String>(), imageFiles())

            File(imageDirectory, "c.jpg").writeText("broken")
            val problem = images.reduced(PickedImage.Capture("c.jpg"), limits) { error("not sent") }
            assertEquals(ProfileUploadReason.UnsupportedType, problem)
            assertEquals(emptyList<String>(), imageFiles())
        }

    @Test
    fun `an image is read off the main thread`() =
        runBlocking {
            val source = uriOf(picture("source.jpg"))
            val job = launch { ProfileImages(appContext).reduced(PickedImage.Gallery(source), limits) { null } }
            yield()
            // The first step handed the work to another thread, so this one goes on meanwhile.
            assertFalse(job.isCompleted)
            job.join()
        }

    @Test
    fun `a path instead of a content URI is refused`() =
        runBlocking {
            val own = Uri.fromFile(picture("own.jpg"))

            val problem = images.reduced(PickedImage.Gallery(own), limits) { error("not sent") }

            assertEquals(ProfileUploadReason.Unknown, problem)
        }

    @Test
    fun `the provider names a file of the directory and refuses every other`() {
        assertEquals("content", uriOf(File(imageDirectory, "photo.jpg")).scheme)
        for (outside in listOf(
            File(appContext.cacheDir, "other.jpg"),
            File(appContext.filesDir, "other.jpg"),
            File(imageDirectory, "../other.jpg"),
        )) {
            assertThrows(IllegalArgumentException::class.java) { uriOf(outside) }
        }
    }

    @Test
    fun `the manifest declares the one provider, closed, and no permission`() {
        val packages = appContext.packageManager
        val name = ComponentName(appContext, ProfileImageProvider::class.java)
        val provider = packages.getProviderInfo(name, PackageManager.GET_META_DATA)
        assertFalse(provider.exported)
        assertTrue(provider.grantUriPermissions)
        assertEquals(appContext.packageName + ".profile-images", provider.authority)

        val own = packages.getPackageInfo(appContext.packageName, PackageManager.GET_PERMISSIONS)
        assertFalse(own.requestedPermissions.orEmpty().contains(android.Manifest.permission.CAMERA))
        assertTrue(own.requestedPermissions.orEmpty().none { "MEDIA" in it || "STORAGE" in it })
    }

    @Test
    fun `the capture intent grants its one target`() {
        val target = uriOf(File(imageDirectory, "photo.jpg"))

        val intent = CapturePhoto().createIntent(appContext, target)

        assertEquals(MediaStore.ACTION_IMAGE_CAPTURE, intent.action)
        assertNotEquals(0, intent.flags and Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        assertNotNull(intent.clipData)
        assertEquals(1, intent.clipData?.itemCount)
        assertEquals(target, intent.clipData?.getItemAt(0)?.uri)
    }
}
