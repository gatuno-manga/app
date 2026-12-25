package com.gatuno.features.profile

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.ByteArrayOutputStream
import java.io.File

private const val ROTATE_90 = 6
private const val TOLERANCE = 40

/** Less than the picture data of a small photo, so the header stays. */
private const val CUT = 60

/** The reduction over the decoder and the encoder of a device, with JPEG photos. */
class ImageReductionInstrumentedTest {
    @get:Rule
    val folder = TemporaryFolder()

    private val limits = ProfileImageLimits(64u, 85u)
    private val copy by lazy { File(folder.root, "copy.jpg") }

    /** Red on the left half, blue on the right. */
    private fun halves(
        width: Int,
        height: Int,
    ): Bitmap {
        val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(Color.BLUE)
        canvas.drawRect(0f, 0f, width / 2f, height.toFloat(), Paint().apply { color = Color.RED })
        return bitmap
    }

    private fun Bitmap.bytes(format: Bitmap.CompressFormat = Bitmap.CompressFormat.JPEG): ByteArray =
        ByteArrayOutputStream().also { compress(format, 95, it) }.toByteArray()

    /** The JPEG with an EXIF block that holds only an orientation. */
    private fun ByteArray.turned(orientation: Int): ByteArray {
        val tiff =
            byteArrayOf(0x4D, 0x4D, 0, 0x2A, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, orientation.toByte()) +
                ByteArray(6)
        val body = "Exif".toByteArray() + byteArrayOf(0, 0) + tiff
        val header = byteArrayOf(0xFF.toByte(), 0xE1.toByte(), 0, (body.size + 2).toByte())
        return copyOfRange(0, 2) + header + body + copyOfRange(2, size)
    }

    private fun reduce(bytes: ByteArray): ProfileUploadReason? {
        val source = File(folder.root, "source").apply { writeBytes(bytes) }
        return reduceImage(sourceOf(source), copy, limits)
    }

    private fun reduced(bytes: ByteArray): Bitmap {
        assertNull(reduce(bytes))
        val bounds = BitmapFactory.Options()
        val picture = checkNotNull(BitmapFactory.decodeFile(copy.path, bounds))
        assertEquals("image/jpeg", bounds.outMimeType)
        return picture
    }

    private fun assertColor(
        expected: Int,
        actual: Int,
    ) {
        val apart = listOf(Color.red(expected) - Color.red(actual), Color.green(expected) - Color.green(actual))
        val blue = Color.blue(expected) - Color.blue(actual)
        assertTrue(Integer.toHexString(actual), (apart + blue).all { it in -TOLERANCE..TOLERANCE })
    }

    @Test
    fun a_wide_photo_gets_the_width_of_the_limit_and_keeps_its_shape() {
        val picture = reduced(halves(200, 100).bytes())

        assertEquals(64 to 32, picture.width to picture.height)
        assertColor(Color.RED, picture.getPixel(8, 16))
        assertColor(Color.BLUE, picture.getPixel(56, 16))
    }

    @Test
    fun a_narrow_photo_is_not_enlarged() {
        val picture = reduced(halves(40, 100).bytes())

        assertEquals(40 to 100, picture.width to picture.height)
    }

    @Test
    fun a_photo_is_turned_as_its_EXIF_says() {
        val picture = reduced(halves(200, 100).bytes().turned(ROTATE_90))

        // Seen upright: 100 wide and 200 tall, the left half of the sensor on top.
        assertEquals(64 to 128, picture.width to picture.height)
        assertColor(Color.RED, picture.getPixel(32, 16))
        assertColor(Color.BLUE, picture.getPixel(32, 112))
    }

    @Test
    fun what_was_clear_is_white() {
        val clear = Bitmap.createBitmap(20, 20, Bitmap.Config.ARGB_8888)

        val picture = reduced(clear.bytes(Bitmap.CompressFormat.PNG))

        assertColor(Color.WHITE, picture.getPixel(10, 10))
    }

    @Test
    fun a_file_that_is_no_image_is_of_an_unsupported_type() {
        assertEquals(ProfileUploadReason.UnsupportedType, reduce("not an image at all".toByteArray()))
    }

    @Test
    fun an_image_that_ends_early_fails_as_unknown() {
        val whole = halves(200, 100).bytes()

        assertEquals(ProfileUploadReason.Unknown, reduce(whole.copyOf(whole.size - CUT)))
    }

    @Test
    fun a_photo_of_a_hundred_megapixels_is_reduced() {
        val photo = Bitmap.createBitmap(12_000, 9_000, Bitmap.Config.RGB_565).apply { eraseColor(Color.BLUE) }
        val bytes = photo.bytes()
        photo.recycle()

        val picture = reduced(bytes)

        assertEquals(64 to 48, picture.width to picture.height)
    }
}
