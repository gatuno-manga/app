package com.gatuno.designsystem.image

import android.graphics.BitmapFactory
import android.media.ExifInterface
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.FileInputStream
import java.io.FileNotFoundException
import java.io.IOException
import kotlin.coroutines.CoroutineContext

/**
 * Where the file of one page of a chapter comes from. It is the reader object of the Rust core,
 * asked by chapter and position; no image bytes cross the FFI.
 */
interface PageSource {
    /** The path of the file of the page, downloaded first when it is not stored. */
    suspend fun file(): String

    /**
     * Waits until the page, whose [file] just failed, may be asked for again, and answers true
     * then; false when it is not to be asked for again. Cancelling the call ends the wait.
     */
    suspend fun mayAskAgain(): Boolean

    /** The file [file] answered was gone when it was opened: the next [file] fetches it again. */
    suspend fun missing()

    /** The file [file] answered does not decode: the next [file] fetches it again. */
    suspend fun undecodable()
}

/** The size of a page file in pixels, and whether a part of it can be decoded on its own. */
data class PageSize(
    val width: Int,
    val height: Int,
    val tileable: Boolean,
)

/** A page file that is there and is not a picture. */
class UndecodablePageException : IOException("The page file is not a picture")

private val TILEABLE_TYPES = setOf("image/jpeg", "image/png", "image/webp", "image/heif", "image/heic")

/**
 * The open file of the page. A file that is gone is reported and asked for once more (decision
 * 47): the second time fails. Once the file is open an eviction cannot take it from the reader.
 */
internal suspend fun PageSource.open(): FileInputStream {
    val first = openOrNull(file())
    if (first != null) return first
    missing()
    val path = file()
    return openOrNull(path) ?: throw MissingImageFileException(path)
}

private fun openOrNull(path: String): FileInputStream? =
    try {
        FileInputStream(path)
    } catch (_: FileNotFoundException) {
        null
    }

/**
 * Fetches the file of the page and reads its size from its header, decoding no pixel.
 *
 * @throws UndecodablePageException when the file is not a picture, after reporting it.
 */
suspend fun PageSource.readSize(context: CoroutineContext = Dispatchers.IO): PageSize {
    val size = open().use { first -> withContext(context) { sizeOf(first) } }
    if (size != null) return size
    undecodable()
    throw UndecodablePageException()
}

private fun sizeOf(file: FileInputStream): PageSize? {
    val options = BitmapFactory.Options().apply { inJustDecodeBounds = true }
    BitmapFactory.decodeFileDescriptor(file.fd, null, options)
    if (options.outWidth <= 0 || options.outHeight <= 0) return null
    // A rotated picture is shown turned by the decoder, and its parts cannot be cut out as they are.
    val turned = turnedBySideways(file)
    val upright = turned == Turn.Upright
    return PageSize(
        width = if (turned == Turn.Sideways) options.outHeight else options.outWidth,
        height = if (turned == Turn.Sideways) options.outWidth else options.outHeight,
        tileable = upright && options.outMimeType in TILEABLE_TYPES,
    )
}

private enum class Turn { Upright, Flipped, Sideways }

private fun turnedBySideways(file: FileInputStream): Turn {
    val orientation =
        try {
            file.channel.position(0)
            ExifInterface(file).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)
        } catch (_: IOException) {
            ExifInterface.ORIENTATION_NORMAL
        }
    return when (orientation) {
        ExifInterface.ORIENTATION_NORMAL, ExifInterface.ORIENTATION_UNDEFINED -> Turn.Upright
        ExifInterface.ORIENTATION_ROTATE_90,
        ExifInterface.ORIENTATION_ROTATE_270,
        ExifInterface.ORIENTATION_TRANSPOSE,
        ExifInterface.ORIENTATION_TRANSVERSE,
        -> Turn.Sideways

        else -> Turn.Flipped
    }
}
