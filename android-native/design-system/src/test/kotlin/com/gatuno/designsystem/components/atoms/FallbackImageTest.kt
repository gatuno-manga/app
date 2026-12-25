package com.gatuno.designsystem.components.atoms

import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.assertCountEquals
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.unit.dp
import com.gatuno.core.ffi.ImageException
import com.gatuno.core.ffi.ImageResource
import com.gatuno.designsystem.image.COVER
import com.gatuno.designsystem.image.ImagePaths
import com.gatuno.designsystem.image.ImagePathsProvider
import com.gatuno.designsystem.image.ScriptedImagePaths
import com.gatuno.designsystem.image.storedPicture
import com.gatuno.designsystem.theme.GatunoTheme
import com.gatuno.designsystem.theme.ThemeChoice
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import kotlin.coroutines.EmptyCoroutineContext

private const val FALLBACK = "fallback"

/** The picture of the caller shows when there is no image, and never while one may come (`USER-C16`). */
@RunWith(RobolectricTestRunner::class)
class FallbackImageTest {
    @get:Rule
    val rule = createComposeRule()

    @get:Rule
    val folder = TemporaryFolder()

    private val answer = CompletableDeferred<String>()
    private var resource: ImageResource? by mutableStateOf(COVER)

    private fun show(paths: ImagePaths = ScriptedImagePaths({ answer.await() })) =
        rule.setContent {
            GatunoTheme(ThemeChoice.Light, false) {
                ImagePathsProvider(paths, EmptyCoroutineContext) {
                    FallbackImage(resource, Modifier.size(96.dp)) { Text(FALLBACK) }
                }
            }
        }

    private fun assertNoSemanticsOfItsOwn() =
        rule.onAllNodes(SemanticsMatcher.keyIsDefined(SemanticsProperties.ContentDescription)).assertCountEquals(0)

    @Test
    fun an_image_that_loads_never_shows_the_fallback() {
        show()
        rule.onNodeWithText(FALLBACK).assertDoesNotExist()
        answer.complete(storedPicture(folder.root))
        rule.waitForIdle()
        rule.onNodeWithText(FALLBACK).assertDoesNotExist()
        assertNoSemanticsOfItsOwn()
    }

    @Test
    fun an_image_that_failed_offline_replaces_the_fallback_after_the_reconnection() {
        val paths = ScriptedImagePaths({ throw ImageException.Unreachable() }, { answer.await() })
        show(paths)
        rule.waitForIdle()
        paths.reconnect()
        rule.waitForIdle()
        assertEquals(2, paths.asked.size)
        rule.onNodeWithText(FALLBACK).assertExists()

        answer.complete(storedPicture(folder.root))
        rule.waitForIdle()
        rule.onNodeWithText(FALLBACK).assertDoesNotExist()
        assertNoSemanticsOfItsOwn()
    }

    @Test
    fun an_image_that_fails_and_a_missing_one_show_it() {
        show()
        answer.completeExceptionally(ImageException.Unreachable())
        rule.waitForIdle()
        rule.onNodeWithText(FALLBACK).assertExists()
        assertNoSemanticsOfItsOwn()

        resource = null
        rule.waitForIdle()
        rule.onNodeWithText(FALLBACK).assertExists()
    }
}
