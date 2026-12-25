package com.gatuno.designsystem.components.atoms

import android.content.Context
import android.graphics.Bitmap
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import coil3.EventListener
import coil3.request.ImageRequest
import coil3.request.SuccessResult
import com.gatuno.designsystem.image.COVER
import com.gatuno.designsystem.image.LocalImageLoader
import com.gatuno.designsystem.image.ScriptedImagePaths
import com.gatuno.designsystem.image.imageLoaderBuilder
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import java.io.File
import kotlin.coroutines.EmptyCoroutineContext

private const val COVER_WIDTH = 600
private const val COVER_HEIGHT = 900

/** The blurred picture behind a hero is decoded small, and beside the cover it is made of. */
@RunWith(RobolectricTestRunner::class)
class BackdropImageTest {
    @get:Rule
    val rule = createComposeRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val context: Context = ApplicationProvider.getApplicationContext()

    private fun largeCover(): String {
        val file = File(folder.root, "large.png")
        val picture = Bitmap.createBitmap(COVER_WIDTH, COVER_HEIGHT, Bitmap.Config.ARGB_8888)
        file.outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return file.path
    }

    @Test
    fun it_is_decoded_small_and_leaves_the_cover_in_memory_alone() {
        val decoded = mutableListOf<SuccessResult>()
        val listener =
            object : EventListener() {
                override fun onSuccess(
                    request: ImageRequest,
                    result: SuccessResult,
                ) {
                    decoded += result
                }
            }
        val path = largeCover()
        val loader =
            imageLoaderBuilder(context, ScriptedImagePaths({ path }))
                .coroutineContext(EmptyCoroutineContext)
                .eventListener(listener)
                .build()

        rule.setContent {
            CompositionLocalProvider(LocalImageLoader provides loader) {
                BackdropImage(COVER, Modifier.size(390.dp, 620.dp))
            }
        }
        rule.waitForIdle()

        val result = decoded.single()
        assertEquals(BACKDROP_PX, result.image.width)
        assertEquals(BACKDROP_PX * COVER_HEIGHT / COVER_WIDTH, result.image.height)
        assertEquals(setOf("backdrop"), result.memoryCacheKey?.extras?.keys)
    }
}
