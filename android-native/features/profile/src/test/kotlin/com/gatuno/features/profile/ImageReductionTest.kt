package com.gatuno.features.profile

import android.graphics.Bitmap
import android.util.Size
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import java.io.ByteArrayOutputStream
import java.io.File

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class ImageReductionTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val limits = ProfileImageLimits(64u, 85u)
    private val copy by lazy { File(folder.root, "copy.jpg") }

    /** A PNG: see [picture] for why no test of the JVM reads a JPEG. */
    private fun png(
        width: Int,
        height: Int,
    ): ByteArray {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        return ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }.toByteArray()
    }

    private fun reduce(bytes: ByteArray): ProfileUploadReason? {
        val source = File(folder.root, "source").apply { writeBytes(bytes) }
        return reduceImage(sourceOf(source), copy, limits)
    }

    @Test
    fun `a wide image gets the width of the limit and keeps its shape`() {
        assertNull(reduce(png(200, 100)))

        assertEquals(64 to 32, jpegSize(copy))
    }

    @Test
    fun `a narrow image is not enlarged`() {
        assertNull(reduce(png(40, 100)))

        assertEquals(40 to 100, jpegSize(copy))
    }

    @Test
    fun `a strip is reduced by its height too, so it fits in memory`() {
        assertEquals(Size(10, 8192), reducedSize(Size(73, 60_000), 2048))
        assertEquals(Size(1024, 2276), reducedSize(Size(1080, 2400), 1024))
        assertEquals(Size(1, 4096), reducedSize(Size(1, 100_000), 1024))
    }

    @Test
    fun `a file that is no image is of an unsupported type`() {
        assertEquals(ProfileUploadReason.UnsupportedType, reduce("not an image at all".toByteArray()))
    }

    @Test
    fun `an image that ends early fails as unknown`() {
        val whole = png(200, 100)

        assertEquals(ProfileUploadReason.Unknown, reduce(whole.copyOf(whole.size / 2)))
    }

    @Test
    fun `a file that is not there fails as unknown`() {
        assertEquals(ProfileUploadReason.Unknown, reduceImage(sourceOf(File(folder.root, "none")), copy, limits))
    }
}
