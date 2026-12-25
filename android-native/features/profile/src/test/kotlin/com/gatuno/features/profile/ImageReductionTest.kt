package com.gatuno.features.profile

import android.graphics.Bitmap
import android.util.Size
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.GraphicsMode
import java.io.ByteArrayOutputStream
import java.io.File

/** The marker, the length, the id and the 64 steps of a table. */
private const val TABLE_BYTES = 69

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

    /** The quantisation tables of a JPEG, which follow from its quality alone. */
    private fun tables(jpeg: ByteArray): List<Byte> {
        val start = (0 until jpeg.size - 1).first { jpeg[it] == 0xFF.toByte() && jpeg[it + 1] == 0xDB.toByte() }
        return jpeg.slice(start until start + TABLE_BYTES)
    }

    private fun tablesOf(quality: Int): List<Byte> {
        val bitmap = Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888)
        val out = ByteArrayOutputStream().also { bitmap.compress(Bitmap.CompressFormat.JPEG, quality, it) }
        return tables(out.toByteArray())
    }

    @Test
    fun `the quality is the one of the limits`() {
        assertNull(reduce(png(200, 100)))

        assertEquals(tablesOf(85), tables(copy.readBytes()))
        assertNotEquals(tablesOf(84), tables(copy.readBytes()))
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
