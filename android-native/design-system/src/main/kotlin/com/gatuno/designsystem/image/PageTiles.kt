package com.gatuno.designsystem.image

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapRegionDecoder
import android.graphics.Rect
import coil3.ImageLoader
import coil3.asImage
import coil3.decode.DataSource
import coil3.decode.ImageSource
import coil3.fetch.FetchResult
import coil3.fetch.Fetcher
import coil3.fetch.ImageFetchResult
import coil3.fetch.SourceFetchResult
import coil3.key.Keyer
import coil3.request.Options
import coil3.size.Dimension
import okio.buffer
import okio.source
import java.io.FileInputStream

/** The rows of a page file that one picture holds, every [sample]th pixel of them. */
data class PageRows(
    val lines: IntRange,
    val sample: Int,
    val cut: TileCut,
)

/** Whether a picture is the whole page or a part of it. */
enum class TileCut { Whole, Part }

/**
 * What the decoder makes one picture of: a whole page, or the [rows] of a tall one. Two tiles are
 * equal when they are the same pixels of the same page ([page] names it), whichever object answers
 * for the file.
 */
class PageTile(
    val page: String,
    val rows: PageRows,
    val source: PageSource,
) {
    internal val key: String get() = "page:$page:${rows.sample}:${rows.lines}"

    override fun equals(other: Any?): Boolean = other is PageTile && other.key == key

    override fun hashCode(): Int = key.hashCode()
}

/**
 * The Coil fetcher of a [PageTile]. A whole page is handed to Coil's decoder as its open file. A
 * part of a tall page is cut out here, so that the whole of it is never in memory at full size
 * and no bitmap is larger than a texture may be.
 */
internal class PageTileFetcher(
    private val tile: PageTile,
    private val options: Options,
) : Fetcher {
    override suspend fun fetch(): FetchResult {
        val file = tile.source.open()
        if (tile.rows.cut == TileCut.Whole) {
            return SourceFetchResult(ImageSource(file.source().buffer(), options.fileSystem), null, DataSource.DISK)
        }
        val bitmap = file.use { region(it) }.scaledTo((options.size.width as? Dimension.Pixels)?.px)
        // Uploaded now, off the frame that first draws it.
        bitmap.prepareToDraw()
        return ImageFetchResult(bitmap.asImage(), tile.rows.sample > 1, DataSource.DISK)
    }

    private fun region(file: FileInputStream): Bitmap {
        val decoder = BitmapRegionDecoder.newInstance(file) ?: throw UndecodablePageException()
        try {
            val rows = Rect(0, tile.rows.lines.first, decoder.width, tile.rows.lines.last + 1)
            val options = BitmapFactory.Options().apply { inSampleSize = tile.rows.sample }
            return decoder.decodeRegion(rows, options) ?: throw UndecodablePageException()
        } finally {
            decoder.recycle()
        }
    }

    /** This picture made no wider than [width]: sampling alone stops at a power of 2. */
    private fun Bitmap.scaledTo(width: Int?): Bitmap {
        if (width == null || this.width <= width) return this
        val height = (this.height.toLong() * width / this.width).toInt().coerceAtLeast(1)
        return Bitmap.createScaledBitmap(this, width, height, true).also { if (it !== this) recycle() }
    }

    class Factory : Fetcher.Factory<PageTile> {
        override fun create(
            data: PageTile,
            options: Options,
            imageLoader: ImageLoader,
        ): Fetcher = PageTileFetcher(data, options)
    }
}

/** The memory cache key of a [PageTile]: which pixels of which page. */
internal object PageTileKeyer : Keyer<PageTile> {
    override fun key(
        data: PageTile,
        options: Options,
    ): String = data.key
}
