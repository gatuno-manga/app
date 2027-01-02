package com.gatuno.designsystem.image

import android.graphics.Bitmap
import android.graphics.Color
import android.media.ExifInterface
import coil3.fetch.ImageFetchResult
import coil3.request.Options
import coil3.size.Dimension
import coil3.size.Size
import coil3.toBitmap
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.GraphicsMode
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

/** What is read of a page file, and the part of a tall one that is decoded. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class PageFilesTest {
    @get:Rule
    val folder = TemporaryFolder()

    private class FileSource(
        private val file: File,
    ) : PageSource {
        override suspend fun file(): String = file.path

        override suspend fun mayAskAgain(): Boolean = false

        override suspend fun missing() = Unit

        override suspend fun undecodable() = Unit
    }

    /** A picture 40 wide and 90 tall: red, then green, then blue, 30 rows each. */
    private fun striped(
        name: String,
        format: Bitmap.CompressFormat,
    ): File {
        val bitmap = Bitmap.createBitmap(WIDTH, HEIGHT, Bitmap.Config.ARGB_8888)
        val colours = listOf(Color.RED, Color.GREEN, Color.BLUE)
        for (row in 0 until HEIGHT) {
            for (column in 0 until WIDTH) bitmap.setPixel(column, row, colours[row / STRIPE])
        }
        return folder.newFile(name).also { file ->
            file.outputStream().use { bitmap.compress(format, QUALITY, it) }
        }
    }

    private suspend fun sizeOf(file: File) = FileSource(file).readSize(EmptyCoroutineContext)

    @Test
    fun an_upright_file_can_be_cut() =
        runTest {
            assertEquals(PageSize(WIDTH, HEIGHT, tileable = true), sizeOf(striped("a.png", Bitmap.CompressFormat.PNG)))
        }

    @Test
    fun a_file_turned_sideways_has_its_sides_swapped_and_is_not_cut() =
        runTest {
            val file = striped("turned.jpg", Bitmap.CompressFormat.JPEG)
            ExifInterface(file.path).run {
                setAttribute(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_ROTATE_90.toString())
                saveAttributes()
            }

            assertEquals(PageSize(HEIGHT, WIDTH, tileable = false), sizeOf(file))
        }

    @Test
    fun a_part_holds_its_rows_alone_and_no_wider_than_asked() =
        runTest {
            val file = striped("cut.png", Bitmap.CompressFormat.PNG)
            val rows = PageRows(STRIPE until 2 * STRIPE, 1, TileCut.Part)
            val options = Options(RuntimeEnvironment.getApplication(), size = Size(Dimension(20), Dimension(15)))

            val tile = PageTile("page", rows, FileSource(file))
            val result = PageTileFetcher(tile, options).fetch() as ImageFetchResult
            val bitmap = result.image.toBitmap()

            assertEquals(20 to 15, bitmap.width to bitmap.height)
            assertEquals(Color.GREEN, bitmap.getPixel(10, 0))
            assertEquals(Color.GREEN, bitmap.getPixel(10, bitmap.height - 1))
        }

    private companion object {
        const val WIDTH = 40
        const val HEIGHT = 90
        const val STRIPE = 30
        const val QUALITY = 100
    }
}
