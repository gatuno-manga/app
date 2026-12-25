package com.gatuno.features.profile

import android.content.ContentResolver
import android.graphics.Bitmap
import android.graphics.BlendMode
import android.graphics.Color
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.graphics.PixelFormat
import android.net.Uri
import android.util.Log
import android.util.Size
import com.gatuno.core.ffi.ProfileImageLimits
import com.gatuno.core.ffi.ProfileUploadReason
import java.io.File
import java.io.IOException
import kotlin.math.min
import kotlin.math.roundToInt

private const val LOG_TAG = "ImageReduction"

/**
 * The tallest reduced image, in widths of the limit. The limit is a width alone, and a strip of
 * 2048 by 60000 px would not fit in memory. No photo or screenshot of a phone reaches it.
 */
private const val MAX_HEIGHT_IN_WIDTHS = 4

internal fun sourceOf(file: File): ImageDecoder.Source = ImageDecoder.createSource(file)

internal fun sourceOf(
    resolver: ContentResolver,
    uri: Uri,
): ImageDecoder.Source = ImageDecoder.createSource(resolver, uri)

/**
 * Writes [source] to [copy] as a JPEG inside [limits] (`USER-C8`), and answers why it could not.
 * The image is decoded at its reduced size, so a very large one is never whole in memory. The
 * decoder turns it by its EXIF orientation; the copy has no EXIF, so no place either. Clear parts
 * become white: a JPEG has none, and they would be black.
 */
internal fun reduceImage(
    source: ImageDecoder.Source,
    copy: File,
    limits: ProfileImageLimits,
): ProfileUploadReason? {
    val decoding = Decoding(limits.maxWidth.toInt())
    val picture = decoding.run(source) ?: return decoding.problem
    return try {
        val written =
            copy.outputStream().use { picture.compress(Bitmap.CompressFormat.JPEG, limits.jpegQuality.toInt(), it) }
        if (written) null else ProfileUploadReason.Unknown
    } finally {
        picture.recycle()
    }
}

/** [size] scaled down to [maxWidth], never up. */
internal fun reducedSize(
    size: Size,
    maxWidth: Int,
): Size {
    val byWidth = maxWidth.toDouble() / size.width
    val byHeight = maxWidth.toDouble() * MAX_HEIGHT_IN_WIDTHS / size.height
    val scale = min(1.0, min(byWidth, byHeight))
    return Size(
        (size.width * scale).roundToInt().coerceAtLeast(1),
        (size.height * scale).roundToInt().coerceAtLeast(1),
    )
}

/** One decode, which knows whether the bytes were of an image at all. */
private class Decoding(
    private val maxWidth: Int,
) {
    /** Why [run] answered null: no kind of image the device reads, or one it cannot read whole. */
    var problem: ProfileUploadReason = ProfileUploadReason.Unknown
        private set
    private var recognised = false

    /** Another app serves the bytes of a gallery image, so any exception can come out of a read. */
    @Suppress("TooGenericExceptionCaught")
    fun run(source: ImageDecoder.Source): Bitmap? =
        try {
            ImageDecoder.decodeBitmap(source) { decoder, info, _ -> decoder.reduceTo(info.size) }
        } catch (failure: ImageDecoder.DecodeException) {
            val unread = failure.error == ImageDecoder.DecodeException.SOURCE_EXCEPTION
            if (!recognised && !unread) problem = ProfileUploadReason.UnsupportedType
            failed(failure)
        } catch (failure: IOException) {
            failed(failure)
        } catch (failure: RuntimeException) {
            failed(failure)
        } catch (failure: OutOfMemoryError) {
            failed(failure)
        }

    @Suppress("HardcodedColor") // it is part of the picture, not of a theme
    private fun ImageDecoder.reduceTo(size: Size) {
        recognised = true
        val reduced = reducedSize(size, maxWidth)
        setTargetSize(reduced.width, reduced.height)
        // Pixels the compressor can read, in the one colour space every client shows alike.
        allocator = ImageDecoder.ALLOCATOR_SOFTWARE
        setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
        setPostProcessor { canvas ->
            canvas.drawColor(Color.WHITE, BlendMode.DST_OVER)
            PixelFormat.OPAQUE
        }
    }

    /** The type alone: a message can name the file. */
    private fun failed(failure: Throwable): Bitmap? {
        Log.w(LOG_TAG, "could not read the image: ${failure.javaClass.simpleName}")
        return null
    }
}
